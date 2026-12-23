use rune::{AppSpec, Cx, El, TextEdit, Titlebar};
use rune_kit::{Kit,CodeEditor};

struct State { code: TextEdit }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    CodeEditor::new(&s.code).language("rust").on_edit(|s: &mut State| &mut s.code)
        .build(&Kit::neutral(cx.system_dark()))
}

fn main() {
    rune::App::new(AppSpec::new("Idea", (1180.,760.), || State { code: TextEdit::new("") }, view))
        .titlebar(Titlebar::new(52.)).run();
}
