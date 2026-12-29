//! The accessibility interface of macOS, wrapped so that nothing else here needs unsafe code for it.

use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXUIElement, AXValue, AXValueType,
};
use objc2_core_foundation::{
    CFArray, CFAttributedString, CFBoolean, CFDate, CFDateFormatter, CFDateFormatterStyle, CFNull,
    CFNumber, CFRange, CFRetained, CFString, CFType, CFURL, CGPoint, CGSize, Type,
};
use openctrl_core::screen::Trouble;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::time::Duration;

/// How long an app may take for one answer.
pub const ANSWER: Duration = Duration::from_millis(250);

/// A control, a window or an app, as its owner shows it. Two are equal if they are the same thing on the screen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Element(CFRetained<AXUIElement>);

/// What an attribute can hold, as far as openctrl uses it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Flag(bool),
    Point(f64, f64),
    Size(f64, f64),
    /// Start and length, in UTF-16 units.
    Range(usize, usize),
    One(Element),
    Many(Vec<Element>),
}

pub type Answer = Result<Value, Failed>;

impl Failed {
    /// The element said that it does not have this. After anything else there may be something that nobody has seen.
    pub fn is_nothing(self) -> bool {
        self == Failed::Unknown
    }
}

/// Whether one of them did not come in time.
pub fn is_late(answers: &[Answer]) -> bool {
    answers.contains(&Err(Failed::NoAnswer))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The element does not exist any more.
    Gone,
    NoAnswer,
    NotPermitted,
    /// This element does not have this attribute or action, so nothing happened.
    Unknown,
    /// It has it, but in a form that openctrl does not know.
    Unreadable,
    /// Something else, with the number that the system gives it.
    Other(i32),
}

impl From<Failed> for Trouble {
    /// For questions. After something was sent, see `act::after_sending`.
    fn from(failed: Failed) -> Trouble {
        match failed {
            Failed::Gone => Trouble::Gone,
            Failed::NoAnswer => Trouble::NoAnswer,
            Failed::NotPermitted => Trouble::NotPermitted("Accessibility".into()),
            Failed::Unknown => Trouble::Failed("The control does not offer this.".into()),
            Failed::Unreadable => {
                Trouble::Failed("openctrl cannot read what the control shows.".into())
            }
            Failed::Other(number) => Trouble::Failed(format!("macOS answered {number}.")),
        }
    }
}

fn outcome(error: AXError) -> Result<(), Failed> {
    Err(match error {
        AXError::Success => return Ok(()),
        AXError::InvalidUIElement => Failed::Gone,
        AXError::CannotComplete => Failed::NoAnswer,
        AXError::APIDisabled => Failed::NotPermitted,
        AXError::AttributeUnsupported
        | AXError::ActionUnsupported
        | AXError::NotificationUnsupported
        | AXError::ParameterizedAttributeUnsupported
        | AXError::NotImplemented
        | AXError::NoValue => Failed::Unknown,
        AXError(number) => Failed::Other(number),
    })
}

/// Names of attributes that are asked for together.
pub struct Names(CFRetained<CFArray<CFString>>);

impl Names {
    pub fn new(names: &[&str]) -> Names {
        let names: Vec<_> = names.iter().map(|name| CFString::from_str(name)).collect();
        Names(CFArray::from_retained_objects(&names))
    }
}

/// From now on no question of this process waits longer than `limit`.
pub fn limit_answers(limit: Duration) {
    // SAFETY: takes nothing. For this element the limit counts for the whole process, as documented.
    unsafe {
        AXUIElement::new_system_wide().set_messaging_timeout(limit.as_secs_f32());
    }
}

impl Element {
    pub fn app(pid: u32) -> Element {
        // SAFETY: any number is allowed. One without a process only makes later questions fail.
        Element(unsafe { AXUIElement::new_application(pid.cast_signed()) })
    }

    /// Whatever has the keyboard, in any app.
    pub fn whole_system() -> Element {
        // SAFETY: takes nothing.
        Element(unsafe { AXUIElement::new_system_wide() })
    }

    pub(super) fn raw(&self) -> &AXUIElement {
        &self.0
    }

    pub(super) fn from_raw(element: &AXUIElement) -> Element {
        Element(element.retain())
    }

    /// The process that shows it. For a dialog this can be another one than the app that asked for it.
    pub fn pid(&self) -> Option<u32> {
        #[cfg(test)]
        if let Some(answer) = super::fake::pid(self) {
            return answer;
        }
        let mut pid = 0;
        // SAFETY: `pid` is a valid place for the answer.
        let error = unsafe { self.0.pid(NonNull::from(&mut pid)) };
        (error == AXError::Success && pid > 0).then_some(pid.cast_unsigned())
    }

    pub fn get(&self, name: &str) -> Answer {
        #[cfg(test)]
        if let Some(answer) = super::fake::get(self, name) {
            return answer;
        }
        let mut value: *const CFType = ptr::null();
        // SAFETY: `value` is a valid place for the answer.
        let error = unsafe {
            self.0
                .copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value))
        };
        outcome(error)?;
        // SAFETY: the system hands this value over to the caller, who has to release it.
        let value = NonNull::new(value.cast_mut()).map(|it| unsafe { CFRetained::from_raw(it) });
        value.as_deref().map_or(Err(Failed::Unknown), read)
    }

    /// A part of the text, counted as the system does it.
    pub fn part(&self, start: usize, count: usize) -> Answer {
        #[cfg(test)]
        if let Some(answer) = super::fake::part(self, start, count) {
            return answer;
        }
        let range = write(&Value::Range(start, count)).ok_or(Failed::Unknown)?;
        let mut value: *const CFType = ptr::null();
        // SAFETY: this name takes a range, and `value` is a valid place for the answer.
        let error = unsafe {
            self.0.copy_parameterized_attribute_value(
                &CFString::from_str("AXStringForRange"),
                &range,
                NonNull::from(&mut value),
            )
        };
        outcome(error)?;
        // SAFETY: the system hands this value over to the caller, who has to release it.
        let value = NonNull::new(value.cast_mut()).map(|it| unsafe { CFRetained::from_raw(it) });
        value.as_deref().map_or(Err(Failed::Unknown), read)
    }

    /// All of them with one question.
    pub fn get_all(&self, names: &Names) -> Result<Vec<Answer>, Failed> {
        #[cfg(test)]
        if super::fake::is_on() {
            self.get("AXRole")?;
            return Ok(names.0.iter().map(|it| self.get(&it.to_string())).collect());
        }
        let mut values: *const CFArray = ptr::null();
        // SAFETY: `names` holds texts only, and `values` is a valid place for the answer.
        let error = unsafe {
            self.0.copy_multiple_attribute_values(
                names.0.as_opaque(),
                AXCopyMultipleAttributeOptions::empty(),
                NonNull::from(&mut values),
            )
        };
        outcome(error)?;
        let values = NonNull::new(values.cast_mut()).ok_or(Failed::Unknown)?;
        // SAFETY: the system hands this list over to the caller, who has to release it.
        let values = unsafe { CFRetained::from_raw(values) };
        // SAFETY: a list from this call holds only objects of the system.
        let values = unsafe { values.cast_unchecked::<CFType>() };
        Ok(values.iter().map(|value| read(&value)).collect())
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.get(name).ok()?.text()
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        self.get(name).ok()?.flag()
    }

    pub fn one(&self, name: &str) -> Option<Element> {
        self.get(name).ok()?.one()
    }

    pub fn many(&self, name: &str) -> Vec<Element> {
        self.get(name).map_or(Vec::new(), Value::many)
    }

    /// Nothing if the element does not say, for whatever reason, but an error if it was too busy to.
    pub fn ask(&self, name: &str) -> Result<Option<Value>, Failed> {
        match self.get(name) {
            Err(failed @ (Failed::NoAnswer | Failed::NotPermitted)) => Err(failed),
            answer => Ok(answer.ok()),
        }
    }

    /// The same, but nothing only if the element says so.
    pub fn sure_one(&self, name: &str) -> Result<Option<Element>, Failed> {
        sure(self.get(name)).map(|it| it.and_then(Value::one))
    }

    /// The same, but empty only if the element says so.
    pub fn sure_many(&self, name: &str) -> Result<Vec<Element>, Failed> {
        sure(self.get(name)).map(|it| it.map_or(Vec::new(), Value::many))
    }

    pub fn can_set(&self, name: &str) -> bool {
        #[cfg(test)]
        if let Some(answer) = super::fake::can_set(self, name) {
            return answer;
        }
        let mut answer = 0;
        // SAFETY: `answer` is a valid place for the answer.
        let error = unsafe {
            self.0
                .is_attribute_settable(&CFString::from_str(name), NonNull::from(&mut answer))
        };
        error == AXError::Success && answer != 0
    }

    pub fn set(&self, name: &str, value: &Value) -> Result<(), Failed> {
        #[cfg(test)]
        if let Some(answer) = super::fake::put(self, name, value) {
            return answer;
        }
        let value = write(value).ok_or(Failed::Unknown)?;
        // SAFETY: the value is of the kind that `write` made for it.
        outcome(unsafe {
            self.0
                .set_attribute_value(&CFString::from_str(name), &value)
        })
    }

    pub fn actions(&self) -> Vec<String> {
        #[cfg(test)]
        if let Some(answer) = super::fake::actions(self) {
            return answer;
        }
        let mut names: *const CFArray = ptr::null();
        // SAFETY: `names` is a valid place for the answer.
        let error = unsafe { self.0.copy_action_names(NonNull::from(&mut names)) };
        let Some(names) = NonNull::new(names.cast_mut()) else {
            return Vec::new();
        };
        // SAFETY: the system hands this list over to the caller, who has to release it.
        let names = unsafe { CFRetained::from_raw(names) };
        if error != AXError::Success {
            return Vec::new();
        }
        // SAFETY: documented as a list of texts.
        let names = unsafe { names.cast_unchecked::<CFString>() };
        names.iter().map(|name| name.to_string()).collect()
    }

    pub fn perform(&self, action: &str) -> Result<(), Failed> {
        #[cfg(test)]
        if let Some(answer) = super::fake::perform(self, action) {
            return answer;
        }
        // SAFETY: takes any name. An unknown one is an error.
        outcome(unsafe { self.0.perform_action(&CFString::from_str(action)) })
    }

    /// What this app shows at a point.
    pub fn at(&self, x: f32, y: f32) -> Result<Element, Failed> {
        #[cfg(test)]
        if let Some(answer) = super::fake::at(x, y) {
            return answer;
        }
        let mut found: *const AXUIElement = ptr::null();
        // SAFETY: `found` is a valid place for the answer.
        let error = unsafe {
            self.0
                .copy_element_at_position(x, y, NonNull::from(&mut found))
        };
        outcome(error)?;
        let found = NonNull::new(found.cast_mut()).ok_or(Failed::Unknown)?;
        // SAFETY: the system hands this element over to the caller, who has to release it.
        Ok(Element(unsafe { CFRetained::from_raw(found) }))
    }
}

impl Value {
    pub fn text(self) -> Option<String> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn flag(self) -> Option<bool> {
        match self {
            Value::Flag(flag) => Some(flag),
            Value::Number(number) => Some(number != 0.0),
            _ => None,
        }
    }

    pub fn number(self) -> Option<f64> {
        match self {
            Value::Number(number) => Some(number),
            Value::Flag(flag) => Some(f64::from(u8::from(flag))),
            _ => None,
        }
    }

    pub fn one(self) -> Option<Element> {
        match self {
            Value::One(element) => Some(element),
            _ => None,
        }
    }

    pub fn many(self) -> Vec<Element> {
        match self {
            Value::Many(elements) => elements,
            _ => Vec::new(),
        }
    }
}

/// Nothing if the element does not have it.
pub fn sure(answer: Answer) -> Result<Option<Value>, Failed> {
    match answer {
        Err(failed) if failed.is_nothing() => Ok(None),
        answer => answer.map(Some),
    }
}

fn read(value: &CFType) -> Answer {
    // In a list of answers an error is a value like any other.
    if let Some(error) = value.downcast_ref::<AXValue>().and_then(error_in) {
        return Err(outcome(error).err().unwrap_or(Failed::Unknown));
    }
    if value.downcast_ref::<CFNull>().is_some() {
        return Err(Failed::Unknown);
    }
    read_value(value).ok_or(Failed::Unreadable)
}

fn error_in(value: &AXValue) -> Option<AXError> {
    unpack(value, AXValueType::AXError, AXError::Success)
}

fn read_value(value: &CFType) -> Option<Value> {
    if let Some(text) = value.downcast_ref::<CFString>() {
        return Some(Value::Text(text.to_string()));
    }
    if let Some(text) = value.downcast_ref::<CFAttributedString>() {
        return Some(Value::Text(text.string()?.to_string()));
    }
    if let Some(date) = value.downcast_ref::<CFDate>() {
        return in_words(date).map(Value::Text);
    }
    if let Some(flag) = value.downcast_ref::<CFBoolean>() {
        return Some(Value::Flag(flag.as_bool()));
    }
    if let Some(number) = value.downcast_ref::<CFNumber>() {
        return number.as_f64().map(Value::Number);
    }
    if let Some(element) = value.downcast_ref::<AXUIElement>() {
        return Some(Value::One(Element(element.retain())));
    }
    if let Some(list) = value.downcast_ref::<CFArray>() {
        // SAFETY: a list from an attribute holds only objects of the system.
        let list = unsafe { list.cast_unchecked::<CFType>() };
        let element = |it: CFRetained<CFType>| it.downcast::<AXUIElement>().ok().map(Element);
        return Some(Value::Many(list.iter().filter_map(element).collect()));
    }
    if let Some(url) = value.downcast_ref::<CFURL>() {
        return Some(Value::Text(url.string().to_string()));
    }
    read_measure(value.downcast_ref::<AXValue>()?)
}

fn read_measure(value: &AXValue) -> Option<Value> {
    // SAFETY: only reads the kind.
    match unsafe { value.r#type() } {
        AXValueType::CGPoint => {
            unpack(value, AXValueType::CGPoint, CGPoint::ZERO).map(|it| Value::Point(it.x, it.y))
        }
        AXValueType::CGSize => unpack(value, AXValueType::CGSize, CGSize::ZERO)
            .map(|it| Value::Size(it.width, it.height)),
        AXValueType::CFRange => {
            let nothing = CFRange {
                location: 0,
                length: 0,
            };
            let range = unpack(value, AXValueType::CFRange, nothing)?;
            let start = usize::try_from(range.location).ok()?;
            Some(Value::Range(start, usize::try_from(range.length).ok()?))
        }
        _ => None,
    }
}

/// As the person's own system writes it.
fn in_words(date: &CFDate) -> Option<String> {
    let (day, time) = (
        CFDateFormatterStyle::MediumStyle,
        CFDateFormatterStyle::ShortStyle,
    );
    // SAFETY: documented to take nothing for the allocator, and nothing for the locale, which is the person's own then.
    let format = unsafe { CFDateFormatter::new(None, None, day, time) }?;
    // SAFETY: as above for the allocator. The other two are there.
    let text = unsafe { CFDateFormatter::new_string_with_date(None, Some(&format), Some(date)) }?;
    Some(text.to_string())
}

fn unpack<T: Copy>(value: &AXValue, kind: AXValueType, mut empty: T) -> Option<T> {
    // SAFETY: every caller passes a place of the type that belongs to the kind.
    let done = unsafe { value.value(kind, NonNull::from(&mut empty).cast::<c_void>()) };
    done.then_some(empty)
}

fn write(value: &Value) -> Option<CFRetained<CFType>> {
    let measure = |kind, place: NonNull<c_void>| {
        // SAFETY: every use below passes a place of the type that belongs to the kind.
        unsafe { AXValue::new(kind, place) }.map(|it| any(&*it))
    };
    match value {
        Value::Text(text) => Some(any(&*CFString::from_str(text))),
        Value::Number(number) => Some(any(&*CFNumber::new_f64(*number))),
        Value::Flag(flag) => Some(any(CFBoolean::new(*flag))),
        Value::One(element) => Some(any(&*element.0)),
        Value::Range(start, length) => {
            let mut range = CFRange {
                location: isize::try_from(*start).ok()?,
                length: isize::try_from(*length).ok()?,
            };
            measure(AXValueType::CFRange, NonNull::from(&mut range).cast())
        }
        Value::Many(elements) => {
            let elements: Vec<_> = elements.iter().map(|it| it.0.clone()).collect();
            Some(any(CFArray::from_retained_objects(&elements).as_opaque()))
        }
        Value::Point(..) | Value::Size(..) => None,
    }
}

fn any(value: &impl AsRef<CFType>) -> CFRetained<CFType> {
    value.as_ref().retain()
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::CFLocale;

    #[test]
    fn a_process_that_does_not_exist_is_an_error_and_not_a_wait() {
        let nobody = Element::app(i32::MAX.cast_unsigned());
        assert!(nobody.get("AXRole").is_err());
        assert!(nobody.many("AXWindows").is_empty());
        assert!(nobody.perform("AXPress").is_err());
    }

    #[test]
    fn values_survive_the_way_to_the_system_and_back() {
        for value in [
            Value::Text("Größe 7 \u{1f600}".into()),
            Value::Number(0.5),
            Value::Flag(true),
            Value::Range(3, 4),
        ] {
            let there = write(&value).unwrap();
            assert_eq!(read(&there), Ok(value));
        }
    }

    /// As the system puts it into a list of answers.
    fn error(error: AXError) -> CFRetained<CFType> {
        let mut error = error;
        let place = NonNull::from(&mut error).cast();
        // SAFETY: the place holds what belongs to this kind.
        let value = unsafe { AXValue::new(AXValueType::AXError, place) };
        any(&*value.unwrap())
    }

    #[test]
    fn an_answer_that_did_not_come_is_not_the_same_as_nothing_there() {
        assert_eq!(read(&error(AXError::NoValue)), Err(Failed::Unknown));
        assert_eq!(
            read(&error(AXError::AttributeUnsupported)),
            Err(Failed::Unknown)
        );
        assert_eq!(read(&error(AXError::CannotComplete)), Err(Failed::NoAnswer));
        assert_eq!(read(&error(AXError::InvalidUIElement)), Err(Failed::Gone));
        assert!(is_late(&[Ok(Value::Flag(true)), Err(Failed::NoAnswer)]));
        assert!(!is_late(&[Ok(Value::Flag(true)), Err(Failed::Unknown)]));
        assert_eq!(sure(Err(Failed::Unknown)), Ok(None));
        assert_eq!(sure(Err(Failed::NoAnswer)), Err(Failed::NoAnswer));
    }

    #[test]
    fn a_date_and_a_text_with_a_look_of_its_own_are_read_as_text() {
        let date = CFDate::new(None, 0.0).unwrap();
        let Ok(Value::Text(date)) = read(date.as_ref()) else {
            panic!("no text")
        };
        assert!(!date.is_empty());
        let text = CFString::from_str("Dear Sam");
        // SAFETY: a text without any attributes.
        let text = unsafe { CFAttributedString::new(None, Some(&text), None) };
        assert_eq!(
            read(text.unwrap().as_ref()),
            Ok(Value::Text("Dear Sam".into()))
        );
    }

    #[test]
    fn what_openctrl_does_not_understand_is_not_taken_for_nothing() {
        let strange = CFLocale::system().unwrap();
        assert_eq!(read(strange.as_ref()), Err(Failed::Unreadable));
    }

    #[test]
    fn the_same_element_is_equal_also_if_it_was_asked_for_twice() {
        assert_eq!(Element::app(1), Element::app(1));
        assert_ne!(Element::app(1), Element::app(2));
    }
}
