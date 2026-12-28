//! What was used. Most services tell it only at the very end of a reply, so until then it is an estimate.

use crate::provider::Prices;
use openctrl_core::ai::Usage;
use rig_core::completion::{CompletionRequest, Usage as Told};
use rig_core::message::{AssistantContent, DocumentSourceKind, Message, UserContent};
use rig_core::streaming::{Item, Relayed, StreamEvent};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Fewer than in most texts, because an estimate should rather be too high.
const LETTERS_IN_A_TOKEN: usize = 3;
/// More than in any text. In English it is about 4, and in other languages it is less.
const MOST_LETTERS_IN_A_TOKEN: u64 = 7;
/// The smallest room that is usual is 2,048. Whoever says much less counts only what is new to it.
const FEWEST_TOKENS: u64 = 1_500;
/// A little more than Anthropic counts for the largest picture. The number of its letters says nothing here.
const TOKENS_IN_A_PICTURE: usize = 5_000;

/// One request and its reply. Clones belong together.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bill(Arc<Mutex<Entry>>);

#[derive(Debug, Default)]
struct Entry {
    picture_letters: usize,
    /// In tokens. Nothing for as long as the request has not left.
    sent: usize,
    /// All that was sent but the picture. A letter counts once, however many bytes it has.
    letters: u64,
    received_letters: usize,
    told: Told,
    /// The service has told everything that it will ever tell.
    whole: bool,
}

impl Bill {
    fn entry(&self) -> MutexGuard<'_, Entry> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn about(&self, request: &CompletionRequest) {
        self.entry().picture_letters = picture_letters(request);
    }

    /// The request leaves now.
    pub(crate) fn sent(&self, body: &[u8]) {
        let mut entry = self.entry();
        let words = body.len().saturating_sub(entry.picture_letters);
        let begins_a_letter = |byte: &&u8| **byte & 0b1100_0000 != 0b1000_0000;
        let letters = body.iter().filter(begins_a_letter).count();
        entry.letters = letters.saturating_sub(entry.picture_letters) as u64;
        let picture = match entry.picture_letters {
            0 => 0,
            _ => TOKENS_IN_A_PICTURE,
        };
        entry.sent = words.div_ceil(LETTERS_IN_A_TOKEN) + picture;
    }

    /// It never got there, or the service did not take it.
    pub(crate) fn nothing(&self) {
        *self.entry() = Entry::default();
    }

    /// How many tokens the service read, if that cannot have been everything. Some model servers leave out what they have no
    /// room for, and say nothing.
    pub(crate) fn cut_at(&self) -> Option<u64> {
        let entry = self.entry();
        let read = entry.told.input_tokens?;
        let is_cut = read >= FEWEST_TOKENS && entry.letters > read * MOST_LETTERS_IN_A_TOKEN;
        is_cut.then_some(read)
    }

    pub(crate) fn take(&self, piece: &Relayed) {
        let mut entry = self.entry();
        match piece {
            Relayed::Usage(usage) => entry.told = *usage,
            Relayed::Done(response) => {
                entry.whole = true;
                if response.usage.is_reported() {
                    entry.told = response.usage;
                }
            }
            Relayed::Item(Item::Event(event)) => entry.received_letters += letters(event),
            Relayed::Origin(_) | Relayed::Item(Item::Unknown(_)) => {}
        }
    }

    fn usage(&self, prices: Option<Prices>) -> Usage {
        let entry = self.entry();
        let told = &entry.told;
        // Nobody can send nothing, so a zero is no answer.
        let sent = told.input_tokens.filter(|tokens| *tokens > 0);
        let received = told.output_tokens.filter(|tokens| *tokens > 0);
        let guess = entry.received_letters.div_ceil(LETTERS_IN_A_TOKEN) as u64;
        let mut usage = Usage {
            sent_tokens: sent.unwrap_or(entry.sent as u64),
            known_tokens: told.cached_input_tokens.unwrap_or_default(),
            received_tokens: match received {
                Some(tokens) if entry.whole => tokens,
                // What Anthropic says at the start is true only for the start.
                tokens => tokens.unwrap_or_default().max(guess),
            },
            dollars: None,
        };
        let kept = told.cache_creation_input_tokens.unwrap_or_default();
        let cost = told.cost.as_ref().filter(|cost| cost.is_complete());
        usage.dollars = match prices {
            _ if usage.sent_tokens == 0 => None,
            Some(prices) => Some(prices.of(&usage, kept)),
            // Half a price would look like a whole one.
            None => cost.map(|cost| cost.total),
        };
        usage
    }
}

/// All of them together.
pub(crate) fn sum(bills: &[Bill], prices: Option<Prices>) -> Usage {
    let mut all = Usage::default();
    let mut with_price = 0;
    for bill in bills {
        let one = bill.usage(prices);
        all.sent_tokens += one.sent_tokens;
        all.known_tokens += one.known_tokens;
        all.received_tokens += one.received_tokens;
        if let Some(dollars) = one.dollars {
            *all.dollars.get_or_insert_default() += dollars;
            with_price += one.sent_tokens + one.received_tokens;
        }
    }
    // If only the service knows the price, a reply that broke off has none. It counts like the others then.
    if let Some(dollars) = &mut all.dollars {
        *dollars *= (all.sent_tokens + all.received_tokens) as f64 / with_price as f64;
    }
    all
}

fn letters(event: &StreamEvent) -> usize {
    match event {
        StreamEvent::Text { text, .. } | StreamEvent::Reasoning { text, .. } => text.len(),
        StreamEvent::Arguments { json, .. } => json.len(),
        // Hidden thinking comes as one block that nobody can read, and is paid for too.
        StreamEvent::End { content, .. } => match content {
            AssistantContent::Reasoning(thinking) if thinking.text.is_empty() => content
                .native_item()
                .map_or(0, |item| item.to_string().len()),
            _ => 0,
        },
        StreamEvent::Start { .. } => 0,
    }
}

/// Only the newest message can hold one. It is sent as base64, which makes four letters of three bytes.
fn picture_letters(request: &CompletionRequest) -> usize {
    let Some(Message::User { content }) = request.chat_history.last().map(AsRef::as_ref) else {
        return 0;
    };
    let letters = |content: &UserContent| match content {
        UserContent::Image(image) => match &image.data {
            DocumentSourceKind::Raw(bytes) => bytes.len().div_ceil(3) * 4,
            DocumentSourceKind::Base64(letters) => letters.len(),
            _ => 0,
        },
        _ => 0,
    };
    content.iter().map(letters).sum()
}
