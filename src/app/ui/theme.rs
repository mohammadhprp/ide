use crate::app::state::State;
use rune::{Align, Color, El, Icon, TextEdit, TextStyle, row, text, text_input};
use rune_kit::Kit;
use rune_kit::syntax::{Syntax, SyntaxTheme};

pub(super) fn code_style() -> TextStyle {
    TextStyle::new(13.0, 400.0).mono().lh(21.0)
}

pub(super) struct Theme {
    pub(super) dark: bool,
    pub(super) kit: Kit,
    pub(super) syntax: SyntaxTheme,
    pub(super) bg: Color,
    pub(super) side: Color,
    pub(super) panel: Color,
    pub(super) surface: Color,
    pub(super) raised: Color,
    pub(super) hover: Color,
    pub(super) pressed: Color,
    pub(super) ink: Color,
    pub(super) muted: Color,
    pub(super) faint: Color,
    pub(super) accent: Color,
    pub(super) accent_soft: Color,
    on_accent: Color,
    pub(super) border: Color,
    pub(super) border_soft: Color,
    pub(super) field: Color,
    pub(super) danger: Color,
    pub(super) warning: Color,
    pub(super) code_bg: Color,
    pub(super) selection: Color,
    pub(super) cursor: Color,
}

impl Theme {
    pub(super) fn new(dark: bool) -> Self {
        let pick =
            |dark_hex: u32, light_hex: u32| Color::srgb(if dark { dark_hex } else { light_hex });
        let bg = pick(0x000000, 0xffffff);
        let side = pick(0x0a0a0a, 0xfafafa);
        let panel = pick(0x0a0a0a, 0xfafafa);
        let surface = pick(0x111111, 0xf5f5f5);
        let raised = pick(0x1a1a1a, 0xffffff);
        let ink = pick(0xededed, 0x171717);
        let muted = pick(0xa1a1a1, 0x666666);
        let faint = pick(0x666666, 0x7d7d7d);
        let accent = pick(0x52a8ff, 0x0068d6);
        let accent_soft = accent.alpha(if dark { 0.16 } else { 0.10 });
        let on_accent = pick(0x000000, 0xffffff);
        let border = pick(0x262626, 0xe5e5e5);
        let border_soft = pick(0x1a1a1a, 0xefefef);
        let field = pick(0x111111, 0xf5f5f5);
        let danger = pick(0xff6166, 0xcb2a2f);
        let success = pick(0x62c073, 0x297a3a);
        let warning = pick(0xf7b955, 0x7a4500);
        let code_bg = pick(0x000000, 0xffffff);
        let selection = pick(0x404859, 0xb9d6ff);
        let cursor = pick(0x528bff, 0x0068d6);
        let hover = if dark {
            Color::WHITE.alpha(0.07)
        } else {
            Color::BLACK.alpha(0.05)
        };
        let pressed = if dark {
            Color::WHITE.alpha(0.12)
        } else {
            Color::BLACK.alpha(0.09)
        };

        let mut kit = Kit::neutral(dark);
        {
            let c = &mut kit.c;
            c.page = bg;
            c.bg_base = bg;
            c.bg_deep = bg;
            c.layer_01 = side;
            c.layer_02 = surface;
            c.layer_03 = raised;
            c.layer_04 = pick(0x1f1f1f, 0xeaeaea);
            c.bg_inverse = ink;
            c.bg_contrast = ink;
            c.bg_button_neutral = raised;
            c.bg_icon_button_contrast = ink;
            c.bg_accent = accent;
            c.submit_highlight = Color::WHITE.alpha(0.18);
            c.submit_hover = Color::WHITE.alpha(0.12);
            c.submit_fg = on_accent;
            c.submit_icon = on_accent;
            c.text_base = ink;
            c.text_muted = muted;
            c.text_faint = faint;
            c.text_inverse = bg;
            c.text_contrast = bg;
            c.text_accent = accent;
            c.icon_base = ink;
            c.icon_muted = muted;
            c.icon_faint = faint;
            c.icon_inverse = bg;
            c.icon_contrast = bg;
            c.icon_accent = accent;
            c.border_muted = border_soft;
            c.border_base = border;
            c.border_strong = pick(0x333333, 0xc9c9c9);
            c.border_focus = accent;
            c.hover = hover;
            c.pressed = pressed;
            c.contrast_hover = if dark {
                Color::WHITE.alpha(0.10)
            } else {
                Color::BLACK.alpha(0.08)
            };
            c.contrast_pressed = if dark {
                Color::WHITE.alpha(0.18)
            } else {
                Color::BLACK.alpha(0.14)
            };
            c.scrim = Color::BLACK.alpha(0.35);
            c.knob = ink;
            c.knob_on = on_accent;
            let state = |fg: Color| rune_kit::StateColors {
                bg: fg.alpha(0.14),
                fg,
                border: fg.alpha(0.36),
                icon: fg,
            };
            c.success = state(success);
            c.warning = state(warning);
            c.danger = state(danger);
            c.info = state(accent);
            c.surface_base = surface;
            c.surface_weak = side;
            c.surface_hover = raised;
            c.surface_raised = raised;
            c.surface_raised_base = raised;
            c.surface_raised_hover = pick(0x1f1f1f, 0xeaeaea);
            c.surface_float = raised;
            c.surface_disabled = surface;
            c.border_weak = border_soft;
            c.border_hover = pick(0x333333, 0xc9c9c9);
            c.border_active = accent;
            c.border_disabled = border_soft;
            c.text_strong = ink;
            c.text_weak = muted;
            c.text_invert_strong = bg;
            c.icon_weaker = faint;
            c.std_border = border;
            c.std_icon = muted;
            c.std_icon_invert = bg;
            c.std_icon_strong = ink;
            c.std_text = ink;
        }
        kit.ty.mono = code_style();
        let blue = pick(0x61afef, 0x0068d6);
        let green = pick(0x98c379, 0x297a3a);
        let red = pick(0xe06c63, 0xcb2a2f);
        let syntax = SyntaxTheme::from_kit(&kit)
            .with(Syntax::Comment, pick(0x8b949e, 0x6b7280))
            .with(Syntax::String, green)
            .with(Syntax::Regex, green)
            .with(Syntax::Number, pick(0xd19a66, 0xa4520a))
            .with(Syntax::Keyword, pick(0xc678dd, 0x7820bc))
            .with(Syntax::Type, blue)
            .with(Syntax::Function, blue)
            .with(Syntax::Property, blue)
            .with(Syntax::Attribute, blue)
            .with(Syntax::Link, blue)
            .with(Syntax::Operator, pick(0x56b6c2, 0x0f766e))
            .with(Syntax::Punctuation, pick(0xabb2bf, 0x525252))
            .with(Syntax::Variable, pick(0xe06c75, 0xcb2a2f))
            .with(Syntax::Parameter, pick(0xe5aa69, 0xa4520a))
            .with(Syntax::Heading, red)
            .with(Syntax::Inserted, success)
            .with(Syntax::Deleted, red);

        Self {
            dark,
            kit,
            syntax,
            bg,
            side,
            panel,
            surface,
            raised,
            hover,
            pressed,
            ink,
            muted,
            faint,
            accent,
            accent_soft,
            on_accent,
            border,
            border_soft,
            field,
            danger,
            warning,
            code_bg,
            selection,
            cursor,
        }
    }

    pub(super) fn label(&self, value: &str, size: f32, weight: f32) -> El {
        text(value.to_owned())
            .font(TextStyle::new(size, weight))
            .color(self.ink)
            .truncate()
    }

    pub(super) fn icon(&self, glyph: &'static Icon, size: f32, color: Color) -> El {
        rune::icon(glyph, size).color(color)
    }

    pub(super) fn pill(&self, label: &str, color: Color, glyph: Option<&'static Icon>) -> El {
        let mut pill = row()
            .h(20.)
            .px(6.)
            .gap(4.)
            .items_center()
            .radius(5.)
            .fill(color.alpha(0.12));
        if let Some(glyph) = glyph {
            pill = pill.child(self.icon(glyph, 10., color));
        }
        pill.child(
            text(label.to_owned())
                .font(TextStyle::new(10.5, 600.0))
                .color(color)
                .truncate(),
        )
    }

    pub(super) fn button(&self, key: &str, label: &str, active: bool) -> El {
        row()
            .key(key.to_owned())
            .role("button")
            .label(label.to_owned())
            .h(28.)
            .center()
            .radius(6.)
            .fill(if active {
                self.accent_soft
            } else {
                Color::TRANSPARENT
            })
            .hover(self.hover)
            .press(self.pressed)
    }

    pub(super) fn ghost(&self, key: &str, label: &str, active: bool) -> El {
        self.button(key, label, active).px(9.).child(
            self.label(label, 12.5, 500.)
                .color(if active { self.accent } else { self.muted }),
        )
    }

    pub(super) fn icon_btn(
        &self,
        key: &str,
        glyph: &'static Icon,
        label: &str,
        active: bool,
    ) -> El {
        self.button(key, label, active).w(28.).child(self.icon(
            glyph,
            16.,
            if active { self.accent } else { self.muted },
        ))
    }

    pub(super) fn action(&self, key: &str, glyph: &'static Icon, label: &str, active: bool) -> El {
        self.button(key, label, active)
            .px(9.)
            .gap(5.)
            .child(self.icon(glyph, 13., if active { self.accent } else { self.muted }))
            .child(
                self.label(label, 12.5, 500.)
                    .color(if active { self.accent } else { self.ink }),
            )
    }

    pub(super) fn primary(&self, key: &str, label: &str) -> El {
        self.button(key, label, false)
            .px(11.)
            .fill(self.accent)
            .hover(Color::WHITE.alpha(if self.dark { 0.16 } else { 0.12 }))
            .press(Color::BLACK.alpha(0.12))
            .child(
                text(label.to_owned())
                    .font(TextStyle::new(12.5, 600.0))
                    .color(self.on_accent)
                    .truncate(),
            )
    }

    pub(super) fn secondary(&self, key: &str, label: &str) -> El {
        self.button(key, label, false)
            .px(10.)
            .fill(self.raised)
            .border(1., self.border)
            .child(self.label(label, 12.5, 500.))
    }

    pub(super) fn field(
        &self,
        edit: &TextEdit,
        key: &'static str,
        hint: &str,
        lens: fn(&mut State) -> &mut TextEdit,
    ) -> El {
        text_input(edit, TextStyle::new(12.5, 400.))
            .key(key)
            .label(hint.to_owned())
            .placeholder(hint.to_owned(), self.faint)
            .single_line()
            .color(self.ink)
            .caret(self.cursor, self.selection)
            .align_y(Align::Center)
            .h(28.)
            .px(8.)
            .radius(6.)
            .fill(self.field)
            .border(1., self.border_soft)
            .on_edit(lens)
    }
}
