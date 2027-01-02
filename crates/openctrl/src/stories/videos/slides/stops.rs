//! "Stop", as people call it out while slides are made, in each of the languages that openctrl knows some words of.

use super::*;

/// Nobody thinks of the one right word when something goes wrong.
#[test]
fn whatever_they_call_out_ends_the_slides() {
    for (at, words) in [
        "stop making slides",
        "stop the presentation",
        "quit",
        "सब कुछ रोको",
        "इसे बंद करो",
        "मत करो",
        "எல்லாத்தையும் நிறுத்து",
        "இதை நிறுத்து",
        "நில்லு",
    ]
    .into_iter()
    .enumerate()
    {
        let mut story = Both::new(&format!("calls-out-{at}"));
        story.will_make(&["Water", "Rivers"]);
        let tools = story.tools.clone();
        let thinks = tools.0.thinking.lock().unwrap();
        story.stage.hears(WATER);
        story.is_asked(1);
        story.stage.hears(words);
        drop(thinks);
        story.stage.until("nothing runs", |stage| !stage.works());
        assert!(story.computer.files("documents").is_empty(), "{words}");
        assert_eq!(story.asked(), 1, "{words}");
    }
}

/// The bar showed that the agent works when they began to speak. Its call is over when the word arrives, and it would call again.
#[test]
fn stop_reaches_an_agent_that_has_just_ended_its_call() {
    for (at, words) in ["stop", "रुको", "நிறுத்து"].into_iter().enumerate()
    {
        let mut story = Both::new(&format!("just-ended-{at}"));
        story.computer.shows_what_opens(&story.tools);
        let steps = vec![portion("Water", &["Water"])];
        let call = story.agent(Wants::DoSteps { steps });
        story.stage.until("the bar shows it", |stage| stage.works());
        while !call.is_finished() {
            thread::sleep(Duration::from_millis(2)); // the bar does not hear of it
        }
        assert!(!call.join().unwrap().failed);
        story.stage.hears(words);
        story.stage.until("it says so", |stage| {
            stage.line().starts_with("Stopped. A coding agent")
        });
        story.stage.waits(Duration::from_secs(20));
        let steps = vec![portion("Wells", &["Wells"])];
        let call = story.agent(Wants::DoSteps { steps });
        story.stage.until("it asks", |stage| {
            stage.line() == "Let “A coding agent” go on?"
        });
        story.stage.hears("no");
        story.stage.until("it hears no", |_| call.is_finished());
        assert!(call.join().unwrap().failed, "{words}");
        assert_eq!(story.computer.files("documents").len(), 1, "{words}");
    }
}
