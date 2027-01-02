//! What the engine does for the person while a task runs, such as taking a picture or beginning a recording. The bar goes on showing
//! the task, so what came of it gets here.

use super::{Show, Studio};
use futures::StreamExt;
use gpui::Context;
use openctrl_core::{ForStudio, Scene, Wish};

impl Studio {
    /// Whether it does that by itself. If not, the words are for the task.
    pub(super) fn begins_beside_task(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let (show, mut scenes) = Show::new();
        let does_it = self.engine.beside(wish, show);
        if does_it {
            cx.spawn(async move |this, cx| {
                while let Some(scene) = scenes.next().await {
                    let _ = this.update(cx, |this, cx| this.came_beside_task(scene, cx));
                }
            })
            .detach();
        }
        does_it
    }

    fn came_beside_task(&mut self, scene: Scene, cx: &mut Context<Self>) {
        match scene {
            Scene::Studio(ForStudio::Records) => {} // its sign has come by itself
            Scene::Studio(there) => self.opens(there, cx),
            Scene::Problem { title, text, .. } if self.engine.is_working() => {
                self.says_beside_task(&format!("{title}. {text}"), cx);
            }
            Scene::Problem { title, text, .. } => self.regrets(&title, text, cx),
            // "Saved as", or why there is no picture.
            Scene::Done { text, .. } => self.says_what_came(text, cx),
            Scene::Answer { title, text, .. } => {
                let all: Vec<_> = [title, text]
                    .into_iter()
                    .filter(|it| !it.is_empty())
                    .collect();
                self.says_what_came(all.join(". "), cx);
            }
            _ => {}
        }
    }

    fn says_what_came(&mut self, text: String, cx: &mut Context<Self>) {
        match self.engine.is_working() {
            true => self.says_beside_task(&text, cx),
            false => drop(self.says_surely(text, cx)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::studio::tests::{Desk, picture};
    use gpui::TestAppContext;
    use openctrl_core::album::{Does, Find, Search};
    use openctrl_core::{ForStudio, It, Progress, Scene};

    /// An AI cannot record, and the task may take an hour.
    #[gpui::test]
    fn what_openctrl_does_itself_is_no_addition_to_the_task(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let shows = Scene::Studio(ForStudio::Find(Find {
            does: Does::Show(Search::default()),
            only_here: false,
        }));
        let no_area = Scene::Problem {
            title: "Nothing is recorded".into(),
            text: "Say “record the screen”".into(),
            fix: None,
        };
        let saved = Scene::Done {
            progress: Progress::default(),
            text: "Saved as Mail.png".into(),
            undo: None,
        };
        let hidden = Scene::Answer {
            title: "You hid this window".into(),
            text: String::new(),
            about: None,
            it: It::Hint,
        };
        *desk.engine.beside.borrow_mut() = vec![
            ("take a picture of this", picture()),
            ("take a picture and save it", saved),
            ("record the screen", Scene::Studio(ForStudio::Records)),
            ("show my videos", shows),
            ("record an area", no_area),
            ("take a picture of the mail", hidden),
        ];
        let working = desk.works(cx);
        let told = |desk: &Desk, cx: &mut TestAppContext| {
            let bar = desk.bar(cx);
            bar.read_with(cx, |bar, _| bar.was_told()).unwrap()
        };
        desk.hears("take a picture of this", cx);
        assert!(desk.pictures.did().contains(&"keep".into()));
        desk.hears("take a picture and save it", cx);
        assert_eq!(told(&desk, cx).as_deref(), Some("Saved as Mail.png"));
        desk.hears("take a picture of the mail", cx);
        assert_eq!(told(&desk, cx).as_deref(), Some("You hid this window"));
        for words in ["record the screen", "show my videos", "record an area"] {
            desk.hears(words, cx);
            cx.run_until_parked();
            assert!(desk.engine.added.take().is_empty(), "{words}");
            assert_eq!(desk.shown(cx), Some(working.clone()), "{words}");
        }
        assert!(desk.pictures.did.lock().unwrap().contains(&"search".into()));
        let told = told(&desk, cx);
        assert!(told.is_some_and(|it| it.contains("record the screen")));
        desk.hears("take the train instead", cx);
        assert_eq!(desk.engine.added.take(), ["take the train instead"]);
    }
}
