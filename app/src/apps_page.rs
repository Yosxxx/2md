//! Connect AI: the apps that were found, and what they may read.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ai_apps::{AiApp, Status};
use crate::private::hide_user;
use crate::ringed::ringed;
use crate::shell::Shell;
use crate::theme::{MONO, r};
use crate::widgets::{Kind, button, dot, gutter, heading, label, once, panel, scrolling, small_button, spinner};

const EXAMPLE: &str = "Find the newest document in my Documents folder and summarize it.";

impl Shell {
    pub fn apps_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = self.look.clone();
        let quiet = |text: &'static str| div().px(r(16.)).py(r(12.)).text_color(look.quiet).child(text);
        let step = |title: &str, body: Div| div().flex().flex_col().gap(r(12.)).child(div().flex().items_center().min_h(r(16.)).child(label(title, None, look.quiet))).child(body);

        let mut apps = panel(&look);
        let mut first = true;
        // A line above each part, except the first.
        let mut line = |part: Div| {
            let part = part.when(!first, |this| this.border_t_1().border_color(look.border));
            first = false;
            part
        };
        if let Some(problem) = &self.apps_problem {
            apps = apps.child(line(div().px(r(16.)).py(r(12.)).text_color(look.bad).child(SharedString::from(problem.clone()))));
        } else if let Some(found) = &self.apps {
            if found.is_empty() {
                apps = apps.child(line(quiet("No AI apps were found. Open Claude, Codex, Antigravity, Cursor or VS Code once, then come back here.")));
            }
            for app in found {
                apps = apps.child(line(div().child(self.app_row(app, cx))));
            }
        } else {
            apps = apps.child(line(div().p(r(16.)).child(spinner(look.quiet))));
        }
        if let Some(manual) = &self.manual {
            apps = apps.child(line(self.manual_setup(manual, cx)));
        }

        let shell = cx.weak_entity();
        let copy = small_button("copy-example", &look, "copy", "", "Copy the example").on_click(once(move |_, cx| drop(shell.update(cx, |this, cx| this.copy(EXAMPLE.into(), cx)))));
        let ask = panel(&look).child(quiet("Close the AI app completely and open it again. Then try asking:")).child(
            div().flex().items_center().gap(r(10.)).px(r(16.)).py(r(12.)).border_t_1().border_color(look.border).child(div().flex_1().min_w_0().child(EXAMPLE)).child(copy),
        );
        let private = panel(&look).child(quiet(
            "Apps can read all documents in your user folder and on other drives, so only connect apps you trust. They cannot read hidden folders, AppData (where browsers keep passwords), Windows and program folders, or network drives.",
        ));
        let intro = div().text_color(look.quiet).child("Connect an app, and it can find and read the documents on this computer. The text it reads is sent to that app.");
        let content = div().child(heading(window, "Connect AI", intro)).child(
            div()
                .flex()
                .flex_col()
                .gap(r(28.))
                .px(gutter(window))
                .pb(r(40.))
                .child(step("1. Your AI apps", apps))
                .child(step("2. Restart the app and ask", ask))
                .child(step("What stays private", private)),
        );
        scrolling("apps", &self.scroll_apps, &look, content)
    }

    fn app_row(&self, app: &AiApp, cx: &mut Context<Self>) -> Stateful<Div> {
        let look = &self.look;
        let connected = app.status == Status::Connected;
        let (colour, text) = match app.status {
            Status::Connected => (look.status, "Connected"),
            Status::Outdated => (look.bad, "Needs to be connected again"),
            Status::NotConnected => (look.quiet.opacity(0.7), "Not connected"),
            Status::Unreadable => (look.bad, "Its settings could not be read"),
        };
        let mut details = app.problem.as_deref().map_or_else(|| text.to_string(), hide_user);
        if self.changed.contains(&app.id) && app.problem.is_none() {
            details = format!("{details}. {}", app.next_step);
        }
        let what = if connected { "Disconnect" } else { "Connect" };
        let busy = self.busy.contains(&app.id);
        let (id, shell) = (app.id.clone(), cx.weak_entity());
        let possible = app.status != Status::Unreadable;
        let action = button(SharedString::from(format!("app-{id}")), look, if connected { Kind::Outline } else { Kind::Main }, None, "", &format!("{what} {}", app.name))
            .when(busy, |this| this.child(spinner(if connected { look.quiet } else { look.on_primary })))
            .child(what)
            .map(|this| if possible { this.on_click(once(move |_, cx| drop(shell.update(cx, |this, cx| this.toggle_app(id.clone(), cx))))) } else { this.opacity(0.5) });
        div()
            .id(SharedString::from(format!("row-{}", app.id)))
            .role(Role::ListItem)
            .aria_label(SharedString::from(format!("{}: {details}", app.name)))
            .flex()
            .items_center()
            .gap(r(10.))
            .px(r(16.))
            .py(r(12.))
            .child(dot(colour))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(r(4.))
                    .child(div().line_height(r(19.25)).font_weight(FontWeight::MEDIUM).child(SharedString::from(app.name.clone())))
                    .child(div().text_size(r(13.)).line_height(r(18.57)).text_color(if app.problem.is_some() { look.bad } else { look.quiet }).child(SharedString::from(details))),
            )
            .child(action)
    }

    fn manual_setup(&self, manual: &str, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let open = self.manual_open;
        let (shell, copy, text) = (cx.weak_entity(), cx.weak_entity(), manual.to_string());
        let front = look.foreground;
        // The small triangle of Windows, drawn: it is not in the font.
        let sign = canvas(|_, _, _| (), move |bounds, (), window, _| {
            let (left, top, size) = (bounds.origin.x, bounds.origin.y, bounds.size.width);
            let mut path = PathBuilder::fill();
            if open {
                path.move_to(point(left, top + size * 0.15));
                path.line_to(point(left + size, top + size * 0.15));
                path.line_to(point(left + size * 0.5, top + size * 0.95));
            } else {
                path.move_to(point(left + size * 0.1, top));
                path.line_to(point(left + size * 0.95, top + size * 0.5));
                path.line_to(point(left + size * 0.1, top + size));
            }
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, front);
            }
        })
        .size(r(9.));
        div()
            .px(r(16.))
            .py(r(12.))
            .text_color(look.quiet)
            .child(
                ringed(div().id("manual"), look, 4., 0.5)
                    .role(Role::Button)
                    .aria_label("Manual setup for other apps")
                    .aria_expanded(open)
                    .flex()
                    .items_center()
                    .gap(r(9.))
                    .cursor_pointer()
                    .rounded(px(4.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.foreground)
                    .on_click(move |_, _, cx| {
                        let _ = shell.update(cx, |this, cx| {
                            this.manual_open = !this.manual_open;
                            cx.notify();
                        });
                    })
                    .child(sign)
                    .child("Manual setup for other apps"),
            )
            .when(open, |this| {
                let lines: Vec<SharedString> = hide_user(manual).lines().map(|line| SharedString::from(line.replace(' ', "\u{a0}"))).collect();
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(r(12.))
                        .mt(r(12.))
                        .child("Most AI apps that support MCP accept this in their settings file. Restart the app afterwards. The name of your user folder is hidden here, but it is in the copy, because the AI app needs it.")
                        .child(
                            div()
                                .id("manual-text")
                                .w_full()
                                .overflow_x_scroll()
                                .rounded(r(10.))
                                .border_1()
                                .border_color(look.border)
                                .bg(look.muted)
                                .p(r(12.))
                                .font_family(MONO)
                                .text_size(r(12.))
                                .line_height(r(16.))
                                .text_color(look.foreground)
                                .whitespace_nowrap()
                                .children(lines),
                        )
                        .child(
                            button("copy-manual", look, Kind::Outline, Some("copy"), "Copy setup", "Copy setup")
                                .on_click(once(move |_, cx| drop(copy.update(cx, |this, cx| this.copy(text.clone(), cx))))),
                        ),
                )
            })
    }
}
