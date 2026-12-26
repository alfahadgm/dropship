use eframe::egui;

use crate::overwatch::ServerSelection;
use crate::{
    api,
    ping::{PingResult, Pings},
    ping_icon, visuals,
};

use crate::assets;

/// draw the stars here
pub fn server_list_indicators(
    ui: &mut egui::Ui,
    servers: &[api::KnownServer],
    desired_blocked_servers: &ServerSelection,
    actually_blocked_servers: ServerSelection,
    //
    theme: visuals::Theme,
) {
    servers.into_iter().enumerate().for_each(|(i, server)| {
        let blocked = actually_blocked_servers.has(server);
        let pending = desired_blocked_servers.has(server) != actually_blocked_servers.has(server);

        let color = if pending {
            crate::visuals::color_secondary_faded(i)
        } else {
            if blocked {
                // ui.visuals().weak_text_color()
                visuals::from_theme_alpha(theme, 9)
            } else {
                crate::visuals::color_active(i)
            }
        };

        let text = if pending {
            format!("{} (waiting for game to close..)", server.token)
        } else {
            if blocked {
                format!("{} (blocked)", server.token)
            } else {
                server.token.clone()
            }
        };

        ui.add(
            egui::Image::new(assets::ICON_STAR)
                .fit_to_exact_size(egui::vec2(16., 16.))
                .tint(color),
        )
        .on_hover_text_at_pointer(text);
    });
}

pub fn refresh_ping_button(ui: &mut egui::Ui, has_servers: bool, checking: bool) -> egui::Response {
    ui.label("regions");
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_space(12.0); // match the region list's scroll bar margin
        let label = if checking {
            ui.ctx().request_repaint_after_secs(0.5);
            "pinging..."
        } else {
            "refresh ping"
        };
        let button = egui::Button::new(label).min_size(egui::vec2(112.0, 0.0));
        ui.add_enabled(has_servers && !checking, button)
            .on_hover_text("measure all regions again\n~ indicates a regional estimate")
    })
    .inner
}

/// draw a writable selection
pub fn server_list(
    ui: &mut egui::Ui,
    servers: &[api::KnownServer],
    desired_blocked_servers: &mut ServerSelection,
    blocked_servers: ServerSelection,
    //
    pings: &Pings,
    //
    theme: visuals::Theme,
) -> bool {
    //
    let mut selection_changed = false;

    servers.iter().enumerate().for_each(|(i, server)| {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(button) = server_list_item(
                    ui,
                    server,
                    desired_blocked_servers.has(server),
                    blocked_servers.has(server),
                    i,
                    pings,
                    //
                    theme,
                ) {
                    if button.hovered() || button.clicked() {
                        let unblocked_servers_remaining = servers
                            .iter()
                            .filter(|x| !desired_blocked_servers.has(x))
                            .count();

                        if !desired_blocked_servers.has(server) && unblocked_servers_remaining == 1
                        {
                            if button.clicked() {
                                log::warn!(
                                    "cannot block {} because all servers would be blocked",
                                    server.title.to_ascii_lowercase()
                                );
                            } else if button.secondary_clicked() {
                                desired_blocked_servers.solo(server);
                                selection_changed = true;
                            }
                        } else {
                            if button.clicked() {
                                desired_blocked_servers.toggle(server);
                                selection_changed = true;
                            } else if button.secondary_clicked() {
                                desired_blocked_servers.solo_invert(server);
                                selection_changed = true;
                            }
                        }

                        button.on_hover_text_at_pointer({
                            let text = if desired_blocked_servers.has(server)
                                != blocked_servers.has(server)
                            {
                                format!("{} (waiting for game to close..)", server.token)
                            } else {
                                if desired_blocked_servers.has(server) {
                                    format!("{} (blocked)", server.token)
                                } else {
                                    server.token.clone()
                                }
                            };

                            match pings.get(&server.ping) {
                                Some(Ok(ping)) => match ping.fallback_region {
                                    Some(region) => format!(
                                        "{text}\n~ regional estimate via Google Cloud ({region})\nno ping reply from {}",
                                        server.ping
                                    ),
                                    None => format!("{text}\nround trip to {}", server.ping),
                                },
                                Some(Err(error)) => format!("{text}\nping unavailable: {error}"),
                                None => format!("{text}\nmeasuring ping..."),
                            }
                        });
                    }
                }
            })
        });
    });

    selection_changed
}

/// draw a writable server
pub fn server_list_item(
    ui: &mut egui::Ui,
    server: &api::KnownServer,
    wants_blocked: bool,
    is_blocked: bool,
    i: usize,
    //
    pings: &Pings,
    //
    theme: visuals::Theme,
) -> Option<egui::Response> {
    let mut b = None;

    ui.horizontal(|ui| {
        ui.scope(|ui| {
            let blocked = is_blocked;
            let pending = wants_blocked != is_blocked;

            if pending {
                if !wants_blocked {
                    // TODO
                }
            } else {
                if blocked {
                    ui.style_mut().visuals.widgets.inactive.weak_bg_fill =
                        visuals::from_theme_alpha(theme, 0);
                    ui.style_mut().visuals.widgets.active.weak_bg_fill =
                        visuals::from_theme_alpha(theme, 40);
                    ui.style_mut().visuals.widgets.hovered.weak_bg_fill =
                        visuals::from_theme_alpha(theme, 20);

                    ui.style_mut().visuals.widgets.hovered.weak_bg_fill =
                        crate::visuals::color_secondary_faded(i);

                    ui.style_mut().visuals.override_text_color =
                        Some(ui.style_mut().visuals.weak_text_color());
                } else {
                    // ui.style_mut().visuals.override_text_color =
                    //     Some(crate::visuals::color_primary(i));

                    match theme {
                        visuals::Theme::Light => {
                            ui.style_mut().visuals.widgets.inactive.weak_bg_fill =
                                crate::visuals::color_inactive(i);
                            ui.style_mut().visuals.widgets.active.weak_bg_fill =
                                crate::visuals::color_active(i);
                            ui.style_mut().visuals.widgets.hovered.weak_bg_fill =
                                crate::visuals::color_hovered(i);
                        }
                        visuals::Theme::Dark => {
                            ui.style_mut().visuals.override_text_color =
                                Some(crate::visuals::color_inactive(i));
                        }
                    }

                    // #181818
                    // ui.style_mut().visuals.override_text_color =
                    //     Some(egui::Color32::from_rgb(24, 24, 24));
                }
            }

            ui.style_mut().interaction.selectable_labels = false;

            // let text = if pending { "pending" } else { &server.title };
            let text = &server.title;

            let button = ui.add(egui::Button::new(text).min_size(egui::vec2(
                ui.available_width(),
                ui.spacing().interact_size.y,
            )));

            let rect = button.rect;

            b = Some(button);

            let mut child =
                ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))));

            child.horizontal(|ui| {
                // ui.label(if blocked { "<blocked />" } else { "" });

                if pending {
                    ui.add(egui::Spinner::new().size(16.));
                } else {
                    if blocked {
                        // ui.label("}: blocked :{");
                        ui.add(
                            egui::Image::new(assets::ICON_BAN)
                                .fit_to_exact_size(egui::vec2(16., 16.))
                                .tint(crate::visuals::color_primary(i)),
                        );
                    } else {
                        ui.add(
                            egui::Image::new(assets::ICON_STAR)
                                // TODO font size?
                                .fit_to_exact_size(egui::vec2(16., 16.))
                                .tint(crate::visuals::color_secondary_faded(i)),
                        );
                    }
                }

                draw_ping(ui, rect, pings.get(&server.ping));
            });
        });
    });

    b
}

// Paint inside the button so the latency column never steals clicks from the row.
fn draw_ping(ui: &egui::Ui, row: egui::Rect, ping: Option<&PingResult>) {
    let (icon, text, color) = match ping {
        Some(Ok(reading)) => {
            let prefix = if reading.fallback_region.is_some() {
                "~"
            } else {
                ""
            };
            (
                ping_icon::ping_icon(reading.ms),
                format!("{prefix}{:.0} ms", reading.ms),
                ui.visuals().text_color(),
            )
        }
        Some(Err(_)) => (
            ping_icon::ICON_SIGNAL_BARS_SLASH,
            "—".to_owned(),
            ui.visuals().weak_text_color(),
        ),
        None => (
            ping_icon::ping_icon_cycle(ui.time()),
            "...".to_owned(),
            ui.visuals().weak_text_color(),
        ),
    };
    let icon_rect = egui::Rect::from_center_size(
        row.left_center() + egui::vec2(12.0, 0.0),
        egui::Vec2::splat(12.0),
    );
    let text_rect = ui.painter().text(
        row.left_center() + egui::vec2(70.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        &text,
        egui::FontId::monospace(12.0),
        color,
    );
    if text_rect.left() >= icon_rect.right() + 2.0 {
        egui::Image::new(icon).tint(color).paint_at(ui, icon_rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ping::Measurement;

    #[test]
    fn ping_fits_beside_the_longest_region_in_the_shared_panel() {
        let ctx = egui::Context::default();
        ctx.set_fonts(visuals::fonts());
        egui_extras::install_image_loaders(&ctx);
        let theme = visuals::Theme::Dark;
        ctx.all_styles_mut(|s| visuals::visuals(s, theme));
        let server = api::KnownServer {
            title: "usa - southwest".into(),
            token: "las1".into(),
            bit: 9,
            ping: "192.0.2.1".into(),
            block: "192.0.2.0/24".into(),
        };
        let mut pings = Pings::default();
        for (result, expected) in [
            (None, "..."),
            (
                Some(Ok(Measurement {
                    ms: 42.6,
                    fallback_region: None,
                })),
                "43 ms",
            ),
            (
                Some(Ok(Measurement {
                    ms: 1234.0,
                    fallback_region: Some("us-west4"),
                })),
                "~1234 ms",
            ),
            (Some(Err("timeout".into())), "—"),
        ] {
            let checking = result.is_none();
            if let Some(result) = result {
                pings.finish(server.ping.clone(), result);
            }
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(crate::APP_MINI_WIDTH - 28.0);
                ui.horizontal(|ui| {
                    ui.add_space(36.0);
                    let button = refresh_ping_button(ui, true, checking);
                    assert_eq!(button.enabled(), !checking);
                });
                ui.scope(|ui| {
                    ui.set_width(crate::APP_MINI_WIDTH - 40.0);
                    server_list(
                        ui,
                        std::slice::from_ref(&server),
                        &mut ServerSelection::none(),
                        ServerSelection::none(),
                        &pings,
                        theme,
                    );
                });
            });
            output.textures_delta.clear(); // no renderer in the layout test
            let bounds = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) if t.galley.text() == label => {
                            Some(t.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing label: {label}"))
            };
            assert!(bounds(expected).right() < bounds(&server.title).left());
            assert!(
                bounds("regions").right()
                    < bounds(if checking {
                        "pinging..."
                    } else {
                        "refresh ping"
                    })
                    .left()
            );
        }
    }
}
