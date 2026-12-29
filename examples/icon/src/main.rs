//! Search and copy Material Icons keys.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
use zng::image::{IMAGES, ImageEntry, ImageOptions, ImageVar};
use zng::{
    access::ACCESS,
    clipboard,
    color::filter::{backdrop_blur, drop_shadow, opacity},
    data_view::DataView,
    focus::{DirectionalNav, TabNav, directional_nav, focus_scope, focus_shortcut, tab_nav},
    font::FontName,
    gesture::on_click,
    icon::{self, GlyphIcon, Icon},
    layout::{align, margin, padding},
    prelude::*,
    scroll::{LazyMode, ScrollMode, lazy},
    widget::{background_color, corner_radius},
    wrap,
};

fn main() {
    zng::env::init!();
    // zng::app::print_tracing(tracing::Level::TRACE, true, |t| t.target().contains("focus"));

    APP.defaults().run_window("main", async {
        Window! {
            title = "Icon Example";
            icon = WindowIcon::render(|| {
                Icon! {
                    ico = icon::material::filled::req("lightbulb");
                    ico_color = colors::YELLOW;
                    ico_size = 48;
                    drop_shadow = (0, 0), 3, colors::WHITE;
                }
            });
            child = Scroll! {
                mode = ScrollMode::VERTICAL;
                child_align = Align::FILL;
                child = icons();
            };
            directional_nav = DirectionalNav::Contained;
        }
    })
}

fn icons() -> UiNode {
    let selected_set = var("outlined");
    let search = var(Txt::from_static(""));

    Stack! {
        direction = StackDirection::top_to_bottom();
        padding = 5;
        children_align = Align::TOP;
        children = ui_vec![
            TextInput! {
                id = "search";
                txt = search.clone();
                focus_shortcut = [shortcut!['S'], shortcut![CTRL + 'F'], shortcut![Find]];
                placeholder_txt = "search icons (S)";
                style_fn = zng::text_input::SearchStyle!();
                layout::min_width = 40.vh_pct();
                layout::margin = (15, 0, 0, 0);
            },
            Stack! {
                margin = (10, 0, 20, 0);
                direction = StackDirection::left_to_right();
                toggle::selector = toggle::Selector::single(selected_set.clone());
                spacing = 5;
                children = ui_vec![
                    select_set("filled"),
                    select_set("outlined"),
                    select_set("rounded"),
                    select_set("sharp"),
                    #[cfg(windows)]
                    select_set("windows"),
                ];
            },
            DataView!(
                ::<(&'static str, Txt)>,
                merge_var!(selected_set, search, |f, s| (*f, s.clone())),
                hn!(|a| {
                    if let Some((set, search)) = a.get_new() {
                        let search: Txt = search;

                        #[cfg(windows)]
                        if set == "windows" {
                            let icons = if !search.is_empty() {
                                let s = search.to_lowercase();
                               icon::windows::NAMES.iter().filter(|(k, _)| k.contains(&s)).copied().collect()
                            } else {
                                icon::windows::NAMES.to_vec()
                            };
                            if icons.is_empty() {
                                a.set_view(no_match(&search))
                            } else {
                                a.set_view(show_windows(icons));
                            }
                            return;
                        }

                        let mut icons: Vec<_> = match set {
                            "filled" => icon::material::filled::all().collect(),
                            "outlined" => icon::material::outlined::all().collect(),
                            "rounded" => icon::material::rounded::all().collect(),
                            "sharp" => icon::material::sharp::all().collect(),
                            _ => unreachable!(),
                        };
                        icons.sort_by_key(|(k, _)| *k);
                        if let Some(len) = search.strip_prefix("-len") {
                            let len: usize = len.trim().parse().unwrap_or(0);
                            icons.retain(|f| {
                                f.0.len() >= len
                            });
                        } else if !search.is_empty() {
                            let s = search.to_lowercase();
                            icons.retain(|f| {
                                f.0.contains(&s)
                            });
                        }
                        if icons.is_empty() {
                            a.set_view(no_match(&search))
                        } else {
                            a.set_view(show_font(icons, set));
                        }
                    }
                }),
            ),
        ];
    }
}
fn select_set(key: &'static str) -> UiNode {
    Toggle! {
        child = Text!(key);
        value::<&'static str> = key;
    }
}
fn show_font(icons: Vec<(&'static str, GlyphIcon)>, font_mod: &'static str) -> UiNode {
    show_set(icons, move |name, ico| font_icon_btn(name, ico.clone(), font_mod))
}
#[cfg(windows)]
fn show_windows(icons: Vec<(&'static str, i32)>) -> UiNode {
    show_set(icons, |name, img| windows_icon_btn(name, *img))
}
fn show_set<T: Send + Sync>(
    icons: Vec<(&'static str, T)>,
    icon_btn: impl Fn(&'static str, &T) -> UiNode + Send + Sync + 'static,
) -> UiNode {
    let _scope = tracing::error_span!("show_set").entered();
    let icons_len = icons.len();
    Wrap! {
        spacing = 5;
        children_align = Align::CENTER;
        children = {
            let mut r = vec![];
            icons
                .par_chunks(100)
                .map(|c| {
                    Wrap! {
                        // segment into multiple inlined lazy inited `Wrap!` for better performance.
                        spacing = 5;
                        children_align = Align::CENTER;
                        lazy = {
                            let len = c.len();
                            LazyMode::lazy(wgt_fn!(|_| { wrap::lazy_size(len, 5, (80, 80)) }))
                        };
                        children = {
                            let mut r = vec![];
                            c.par_iter().map(|(name, ico)| icon_btn(name, ico)).collect_into_vec(&mut r);
                            r
                        };
                    }
                })
                .collect_into_vec(&mut r);
            r
        };
        zng::container::child_bottom = Wrap! {
            layout::margin = 30;
            layout::align = Align::CENTER;
            children = ui_vec![
                Text!("{icons_len} results, "),
                Button! {
                    style_fn = style_fn!(|_| zng::button::LinkStyle!());
                    child = Text!("back to search");
                    on_click = hn!(|_| {
                        FOCUS.focus_widget("search", false);
                    });
                },
            ];
        };
    }
}
fn no_match(search: &str) -> UiNode {
    Text! {
        txt = formatx!("no icons found for '{search}'");
        margin = (10, 0, 0, 0);
    }
}

fn font_icon_btn(name: &'static str, ico: icon::GlyphIcon, font_mod: &'static str) -> UiNode {
    icon_btn(
        name,
        Icon! {
            ico = ico.clone();
            ico_size = 48;
        },
        move || expanded_font_icon(name, formatx!("material/{font_mod}/{name}"), ico.clone(), font_mod),
    )
}
#[cfg(windows)]
fn windows_icon_btn(name: &'static str, ico: i32) -> UiNode {
    let ico = IMAGES.image_task(
        async move {
            match icon::windows::read(ico).await {
                Ok(s) => s,
                Err(e) => ImageSource::new_error(e.to_txt()),
            }
        },
        ImageOptions::none(),
        None,
    );
    icon_btn(
        name,
        Image! {
            source = ico.clone();
            layout::size = 48;
        },
        move || expand_windows_icon(name, formatx!("windows/stock/{name}"), ico.clone()),
    )
}
fn icon_btn(name: &'static str, icon: UiNode, expand: impl Fn() -> UiNode + Send + 'static) -> UiNode {
    Button! {
        padding = 2;
        layout::size = (80, 80);
        child = Stack! {
            direction = StackDirection::top_to_bottom();
            spacing = 2;
            children_align = Align::CENTER;
            children = ui_vec![
                icon,
                Text! {
                    txt = name;
                    txt_align = Align::CENTER;
                    font_size = 10;
                    layout::height = 2.em();
                    line_height = 1.em();
                },
            ];
        };
        on_click = hn!(|_| {
            LAYERS.insert(LayerIndex::TOP_MOST, expand());
        });
    }
}

#[cfg(windows)]
fn expand_windows_icon(name: &'static str, full_name: Txt, ico: ImageVar) -> UiNode {
    expand_icon(
        name,
        ico.flat_map(|i| i.flat_entries())
            .present_list_from_iter(wgt_fn!(|(entry, _): (VarEq<ImageEntry>, _)| {
                Stack! {
                    direction = StackDirection::top_to_bottom();
                    spacing = 3;
                    children = ui_vec![
                        size_label(entry.map(|e| formatx!("{}x{}", e.size().width.0, e.size().height.0))),
                        Image! {
                            source = entry.0;

                            background_color = light_dark(colors::WHITE.with_alpha(85.pct()), colors::BLACK.with_alpha(85.pct()));
                            corner_radius = 4;
                            padding = 2;
                        }
                    ];
                }
            })),
        formatx!("ICONS.req(\"{full_name}\")"),
        formatx!("windows::get"),
        formatx!("icon::windows::name_to_id(\"{name}\")"),
    )
}
fn expanded_font_icon(name: &'static str, full_name: Txt, ico: icon::GlyphIcon, font_mod: &'static str) -> UiNode {
    expand_icon(
        name,
        [64, 48, 32, 24, 16]
            .into_iter()
            .map(clmv!(ico, |size| {
                Stack! {
                    direction = StackDirection::top_to_bottom();
                    spacing = 3;
                    children = ui_vec![
                        size_label(formatx!("{size}")),
                        Icon! {
                            ico = ico.clone();
                            ico_size = size;

                            background_color = light_dark(colors::WHITE.with_alpha(85.pct()), colors::BLACK.with_alpha(85.pct()));
                            corner_radius = 4;
                            padding = 2;
                        }
                    ];
                }
            }))
            .into_node(),
        formatx!("ICONS.req(\"{full_name}\")"),
        formatx!("{font_mod}::req"),
        formatx!("icon::{font_mod}::req(\"{name}\")"),
    )
}
fn expand_icon(name: &'static str, ico_sizes_items: UiNode, icons_req_line: Txt, direct_get_header: Txt, direct_get_line: Txt) -> UiNode {
    let opacity = var(0.fct());
    opacity.ease(1.fct(), 200.ms(), easing::linear).perm();
    Container! {
        opacity = opacity.clone();

        id = "expanded-icon";
        widget::modal = true;
        zng::focus::return_focus_on_deinit = true;
        backdrop_blur = 2;
        background_color = light_dark(colors::BLACK.with_alpha(10.pct()), colors::WHITE.with_alpha(10.pct()));
        child_align = Align::CENTER;
        on_click = hn!(|args| {
            if WIDGET.id() == args.target.widget_id() {
                args.propagation.stop();
                ACCESS.click(WINDOW.info().get("close-btn").unwrap().path(), true);
            }
        });
        child = Container! {
            id = "panel";
            background_color = light_dark(colors::WHITE.with_alpha(90.pct()), colors::BLACK.with_alpha(90.pct()));
            focus_scope = true;
            tab_nav = TabNav::Cycle;
            directional_nav = DirectionalNav::Cycle;
            drop_shadow = (0, 0), 4, colors::BLACK;
            child = Stack!(
                children = ui_vec![
                    Stack! {
                        direction = StackDirection::top_to_bottom();
                        spacing = 5;
                        padding = 10;
                        children_align = Align::TOP_LEFT;
                        children = ui_vec![
                            title(name.into()),
                            Stack! {
                                align = Align::CENTER;
                                margin = 10;
                                direction = StackDirection::left_to_right();
                                spacing = 5;
                                children_align = Align::TOP_LEFT;
                                children = ico_sizes_items;
                            },
                            code_copy("ICONS.req".into(), icons_req_line),
                            code_copy(direct_get_header, direct_get_line),
                        ];
                    },
                    Button! {
                        id = "close-btn";
                        icon::ico_size = 14;
                        child = Icon!(icon::material::filled::req("close"));
                        align = Align::TOP_RIGHT;
                        padding = 2;
                        margin = 4;
                        on_click = async_hn!(opacity, |args| {
                            args.propagation.stop();

                            opacity.ease(0.fct(), 150.ms(), easing::linear).perm();
                            opacity.wait_animation().await;

                            LAYERS.remove("expanded-icon");
                        });
                    }
                ]
            );
        };
    }
}

fn title(title: Txt) -> UiNode {
    Text! {
        txt = title;
        font_size = 24;
        txt_align = Align::CENTER;
    }
}

fn size_label(size: impl IntoVar<Txt>) -> UiNode {
    Text! {
        txt = size;
        font_size = 10;
        txt_align = Align::CENTER;
        padding = (0, 20, 0, 0); // clear close button in small width
    }
}

fn code_copy(label: Txt, code: Txt) -> UiNode {
    let enabled = var(true);
    let copy_status = var(Txt::from(""));
    Button! {
        style_fn = zng::button::LightStyle!();
        padding = 2;

        child_start = ICONS.get("copy");
        child_spacing = 4;
        child = Text!(label);

        text::font_family = FontName::monospace();
        mouse::cursor = mouse::CursorIcon::Pointer;
        widget::enabled = enabled.clone();

        tooltip = Tip!(Text!("copy: {code}"));
        tip::disabled_tooltip = Tip!(Text!(copy_status.clone()));

        on_click = async_hn!(enabled, code, copy_status, |_| {
            copy_status.set("copying..");
            enabled.set(false);
            ACCESS.show_tooltip(WIDGET.info().path());

            match clipboard::CLIPBOARD.set_text(code).wait_rsp().await {
                Ok(()) => {
                    copy_status.set("copied!");
                }
                Err(e) => copy_status.set(formatx!("error: {e}")),
            }

            task::deadline(2.secs()).await;
            enabled.set(true);
        });
        when *#gesture::is_hovered {
            background_color = text::FONT_COLOR_VAR.map(|c| c.with_alpha(20.pct()));
        }
    }
}
