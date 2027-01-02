//! The sound, the brightness, what plays, and the colors of Windows.

use super::folders;
use super::input::{self, Input, key};
use super::media;
use super::picture;
use super::post::post;
use super::show;
use super::system::{self, Programs, display};
use super::uia::ABOVE_US;
use crate::screenshot::{self, Whose};
use openctrl_core::action::Dial;
use openctrl_core::screen::{Signal, Trouble};
use std::ffi::c_void;
use std::path::PathBuf;
use windows::Win32::Devices::Display::{
    DISPLAY_BRIGHTNESS, DISPLAYPOLICY_AC, DISPLAYPOLICY_DC, DestroyPhysicalMonitors,
    GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS, PHYSICAL_MONITOR,
    SetMonitorBrightness,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::FOLDERID_Screenshots;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::w;

/// In percent of all there is, for the sound and the brightness.
const STEP: f32 = 10.0;

const NEXT: u16 = 0xb0;
const PREVIOUS: u16 = 0xb1;
const PLAY: u16 = 0xb3;

/// Gives back the name of the folder, if it saved something. `screenshot` saves one and says where.
pub fn turn(
    dial: Dial,
    whose: Whose,
    screenshot: impl FnOnce() -> Result<String, Trouble>,
    signal: &Signal,
) -> Result<Option<String>, Trouble> {
    signal.check()?;
    match dial {
        Dial::Screenshot => return screenshot().map(Some),
        Dial::OpenScreenshot => {
            let last = crate::screenshot::last(whose)?;
            return show::picture(&mut Programs::default(), &last, signal).map(|()| None);
        }
        Dial::Louder => sound(|now, sound| {
            // Whoever wants it louder wants to hear something.
            sound.mute(false)?;
            sound.set(now + STEP)
        }),
        Dial::Quieter => sound(|now, sound| sound.set(now - STEP)),
        Dial::Volume(percent) => sound(|_, sound| {
            sound.set(percent.into())?;
            // Whoever names a volume wants to hear something.
            if percent > 0 {
                sound.mute(false)
            } else {
                Ok(())
            }
        }),
        Dial::SoundOff => sound(|_, sound| sound.mute(true)),
        Dial::SoundOn => sound(|_, sound| sound.mute(false)),
        Dial::Brighter => brightness(|now| now + STEP),
        Dial::Darker => brightness(|now| now - STEP),
        Dial::Brightness(percent) => brightness(|_| percent.into()),
        Dial::PlayOrPause => match media::play_or_pause(signal)? {
            true => Ok(()),
            false => press(key(PLAY), signal),
        },
        Dial::NextTrack => press(key(NEXT), signal),
        Dial::PreviousTrack => press(key(PREVIOUS), signal),
        Dial::DarkMode => colors(false),
        Dial::LightMode => colors(true),
    }?;
    Ok(None)
}

/// A picture of the first of these windows that can be seen, also where another one covers it.
pub(super) fn photograph(
    windows: &[HWND],
    whose: Whose,
    signal: &Signal,
) -> Result<String, Trouble> {
    signal.check()?;
    let mut windows = windows.iter();
    let window = windows
        .find(|it| !system::is_minimized(**it))
        .ok_or_else(|| Trouble::Failed(screenshot::NO_WINDOW.into()))?;
    let picture = picture::of_window(*window).ok_or_else(|| {
        Trouble::Failed("Windows did not give me a picture of this window.".into())
    })?;
    save(&[picture], whose)
}

/// Into the folder where Windows itself puts them.
pub(super) fn save(pictures: &[Vec<u8>], whose: Whose) -> Result<String, Trouble> {
    let failed = |_| Trouble::Failed("Windows has no folder for screenshots.".into());
    let folder = folder().map_err(failed)?;
    screenshot::save(&folder, &now(), pictures, whose)
}

/// By the clock of this computer.
pub fn now() -> [i32; 6] {
    // SAFETY: takes nothing and returns numbers.
    let now = unsafe { GetLocalTime() };
    [
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
    ]
    .map(i32::from)
}

/// Where Windows puts the screenshots that somebody takes with its own keys.
pub fn folder() -> windows::core::Result<PathBuf> {
    folders::path(&FOLDERID_Screenshots)
}

struct Sound(IAudioEndpointVolume);

impl Sound {
    fn set(&self, percent: f32) -> windows::core::Result<()> {
        let part = percent.clamp(0.0, 100.0) / 100.0;
        // SAFETY: only sets a number.
        unsafe { self.0.SetMasterVolumeLevelScalar(part, std::ptr::null()) }
    }

    fn mute(&self, off: bool) -> windows::core::Result<()> {
        // SAFETY: only sets a state.
        unsafe { self.0.SetMute(off, std::ptr::null()) }
    }
}

fn speakers() -> windows::core::Result<Sound> {
    // SAFETY: COM is ready on this thread, and the objects belong to it.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        Ok(Sound(device.Activate(CLSCTX_ALL, None)?))
    }
}

/// `change` gets how loud it is, in percent.
fn sound(change: impl FnOnce(f32, &Sound) -> windows::core::Result<()>) -> Result<(), Trouble> {
    let failed = |_| Trouble::Failed("This computer plays no sound that could be changed.".into());
    let sound = speakers().map_err(failed)?;
    // SAFETY: only reads a number.
    let now = unsafe { sound.0.GetMasterVolumeLevelScalar() }.map_err(failed)?;
    change(now * 100.0, &sound).map_err(failed)
}

/// The keys that many keyboards have for music. Windows gives them to whatever played last.
fn press(input: Input, signal: &Signal) -> Result<(), Trouble> {
    let check = || {
        let front = system::front_window().map(system::app_of);
        match front.is_some_and(system::is_above_us) {
            true => Err(Trouble::OutOfReach(ABOVE_US.into())),
            false => Ok(()),
        }
    };
    input::send(&[input], signal, check, post)
}

/// `change` gets how bright it is, in percent.
fn brightness(change: impl Fn(f32) -> f32) -> Result<(), Trouble> {
    let window = system::front_window().unwrap_or_default();
    let change = |now| change(now).clamp(0.0, 100.0);
    if external(window, change)
        .or_else(|| built_in(change))
        .is_some()
    {
        return Ok(());
    }
    Err(Trouble::Failed(
        "This display does not let apps change its brightness.".into(),
    ))
}

/// A display with a cable, asked through that cable. Nothing if it does not answer.
fn external(window: HWND, change: impl Fn(f32) -> f32) -> Option<()> {
    let display = display(window);
    let mut count = 0;
    // SAFETY: `count` is a valid place for the answer.
    unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(display, &mut count) }.ok()?;
    let mut monitors = vec![PHYSICAL_MONITOR::default(); count.min(16) as usize];
    // SAFETY: the list is as long as it says, and every monitor in it is given back below.
    unsafe { GetPhysicalMonitorsFromHMONITOR(display, &mut monitors) }.ok()?;
    let mut done = None;
    for monitor in &monitors {
        let (handle, mut least, mut now, mut most) = (monitor.hPhysicalMonitor, 0, 0, 0);
        // SAFETY: all three are valid places for the answers.
        if unsafe { GetMonitorBrightness(handle, &mut least, &mut now, &mut most) } != 0
            && most > least
        {
            let range = (most - least) as f32;
            let percent = change(now.saturating_sub(least) as f32 * 100.0 / range);
            let wanted = least + (range * percent / 100.0).round() as u32;
            // SAFETY: only sends a number between the two that the display named.
            if unsafe { SetMonitorBrightness(handle, wanted) } != 0 {
                done = Some(());
            }
        }
    }
    // SAFETY: from the call above, and given back once.
    let _ = unsafe { DestroyPhysicalMonitors(&monitors) };
    done
}

/// The display of a laptop.
fn built_in(change: impl Fn(f32) -> f32) -> Option<()> {
    struct Screen(HANDLE);
    impl Drop for Screen {
        fn drop(&mut self) {
            // SAFETY: opened below and closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
    let access = FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0;
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let plain = FILE_FLAGS_AND_ATTRIBUTES(0);
    let mut now = DISPLAY_BRIGHTNESS::default();
    let size = size_of::<DISPLAY_BRIGHTNESS>() as u32;
    // SAFETY: every place is valid for the size that is given with it.
    unsafe {
        let screen = CreateFileW(
            w!("\\\\.\\LCD"),
            access,
            share,
            None,
            OPEN_EXISTING,
            plain,
            None,
        );
        let screen = Screen(screen.ok()?);
        let (place, mut length) = ((&raw mut now).cast::<c_void>(), 0);
        DeviceIoControl(
            screen.0,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            None,
            0,
            Some(place),
            size,
            Some(&mut length),
            None,
        )
        .ok()?;
        let changed = |now: u8| change(now.into()).round() as u8;
        let wanted = DISPLAY_BRIGHTNESS {
            ucDisplayPolicy: (DISPLAYPOLICY_AC | DISPLAYPOLICY_DC) as u8,
            ucACBrightness: changed(now.ucACBrightness),
            ucDCBrightness: changed(now.ucDCBrightness),
        };
        let place = (&raw const wanted).cast::<c_void>();
        DeviceIoControl(
            screen.0,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            Some(place),
            size,
            None,
            0,
            Some(&mut length),
            None,
        )
        .ok()
    }
}

/// What the page for colors in the settings of Windows changes.
fn colors(light: bool) -> Result<(), Trouble> {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = u32::from(light);
    let place = (&raw const value).cast::<c_void>();
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        // SAFETY: the place is valid for four bytes.
        let error =
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(place), 4) };
        error.ok().map_err(|_| {
            Trouble::Failed("Windows did not take the change of its colors.".into())
        })?;
    }
    let what = w!("ImmersiveColorSet");
    // SAFETY: the text is a constant, and Windows copies it for the apps.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.0 as isize),
            SMTO_ABORTIFHUNG,
            100,
            None,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::taking::WindowsCamera;
    use super::*;
    use openctrl_core::safety::Rules;
    use std::collections::HashSet;
    use std::time::Instant;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::Registry::{RRF_RT_REG_DWORD, RegGetValueW};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    fn turned(dial: Dial) -> Result<Option<String>, Trouble> {
        let signal = Signal::default();
        let screenshot = || {
            let nothing_hidden = Rules::default();
            let look = || Err(Trouble::NoAnswer);
            let camera = &mut WindowsCamera;
            let pictures = screenshot::of_screen(false, &nothing_hidden, &signal, camera, look)?;
            save(&pictures, Whose::Person)
        };
        turn(dial, Whose::Person, screenshot, &signal)
    }

    #[test]
    #[ignore = "changes the colors of the computer for a moment"]
    fn the_colors_change_and_go_back() {
        let turn = turned;
        let before = is_light();
        assert_eq!(turn(Dial::DarkMode), Ok(None));
        let dark = is_light();
        assert_eq!(turn(Dial::LightMode), Ok(None));
        let light = is_light();
        turn(if before {
            Dial::LightMode
        } else {
            Dial::DarkMode
        })
        .unwrap();
        assert!(!dark && light);
    }

    #[test]
    #[ignore = "puts a picture of the screen into a folder for a moment"]
    fn a_screenshot_lands_where_windows_puts_them() {
        let folder = folder().unwrap();
        let files = || -> HashSet<PathBuf> {
            let all = std::fs::read_dir(&folder).unwrap();
            all.map(|file| file.unwrap().path()).collect()
        };
        let before = files();
        let name = turned(Dial::Screenshot).unwrap();
        let new: Vec<_> = files().difference(&before).cloned().collect();
        let [file] = &new[..] else { panic!("{new:?}") };
        let picture = std::fs::read(file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert!(picture.starts_with(b"\x89PNG"));
        assert_eq!(name.as_deref(), folder.file_name().unwrap().to_str());
    }

    #[test]
    #[ignore = "shows a picture of the screen for a moment"]
    fn the_last_screenshot_opens_in_front() {
        let before = system::app_windows_anywhere();
        turned(Dial::Screenshot).unwrap();
        let file = screenshot::last(Whose::Person).unwrap();
        let start = Instant::now();
        let opened = turned(Dial::OpenScreenshot);
        println!("opened after {:?}", start.elapsed());
        let front = system::front_window();
        let mut new = system::app_windows_anywhere();
        new.retain(|it| !before.contains(it));
        for window in &new {
            println!("{:?}: {}", window, system::title(*window));
            // SAFETY: only asks this window to close.
            let _ = unsafe { PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        std::fs::remove_file(file).unwrap();
        assert_eq!(opened, Ok(None));
        assert!(front.is_some_and(|it| new.contains(&it)), "{front:?}");
    }

    #[test]
    #[ignore = "changes the sound of the computer for a moment"]
    fn the_sound_changes_and_goes_back() {
        // SAFETY: stays ready until this thread ends with its test.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let turn = turned;
        let Some((loud, off)) = loudness() else {
            println!("this computer has no sound");
            assert!(matches!(turn(Dial::Louder), Err(Trouble::Failed(_))));
            return;
        };
        set_loudness(50.0, true);
        let louder = (turn(Dial::Louder), loudness().unwrap());
        let silent = (turn(Dial::SoundOff), loudness().unwrap());
        let named = (turn(Dial::Volume(30)), loudness().unwrap());
        set_loudness(loud, off);
        assert_eq!((louder.0, silent.0), (Ok(None), Ok(None)));
        let (now, is_off) = louder.1;
        assert!((now - 60.0).abs() < 1.5 && !is_off, "{now} {is_off}");
        assert!(silent.1.1);
        let (now, is_off) = named.1;
        assert_eq!(named.0, Ok(None));
        assert!((now - 30.0).abs() < 1.5 && !is_off, "{now} {is_off}");
    }

    /// In percent, and whether it is switched off.
    fn loudness() -> Option<(f32, bool)> {
        let sound = speakers().ok()?;
        // SAFETY: only reads a state.
        unsafe {
            let loud = sound.0.GetMasterVolumeLevelScalar().ok()? * 100.0;
            Some((loud, sound.0.GetMute().ok()?.as_bool()))
        }
    }

    fn set_loudness(percent: f32, off: bool) {
        let sound = speakers().unwrap();
        sound.set(percent).unwrap();
        sound.mute(off).unwrap();
    }

    /// Light is what Windows shows if nobody ever chose.
    fn is_light() -> bool {
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let (name, mut value, mut size) = (w!("AppsUseLightTheme"), 1_u32, 4);
        let place = Some((&raw mut value).cast::<c_void>());
        // SAFETY: the place is valid for four bytes.
        let _ = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                RRF_RT_REG_DWORD,
                None,
                place,
                Some(&mut size),
            )
        };
        value != 0
    }
}
