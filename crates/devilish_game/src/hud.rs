//! Plain heads-up display. The final design replaces it in the vertical slice.

use bevy::prelude::*;
use bevy::text::FontSize;
use devilish_sim::data::MAX_METER;
use devilish_sim::{FPS, Phase};

use crate::bridge::{Match, Pause};
use crate::stage::palette;

#[derive(Component, Clone, Copy)]
enum Bar {
    Health(usize),
    /// Health before the current combo, catches up slowly.
    Trail(usize),
    Meter(usize),
}

#[derive(Component, Clone, Copy)]
enum Label {
    Clock,
    Name(usize),
    Combo(usize),
    Announcement,
}

/// Draws the display.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, (update_bars, update_labels));
}

fn text(label: Label, size: f32, color: Color) -> impl Bundle {
    (
        label,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextShadow::default(),
    )
}

fn bar(kind: Bar, color: Color, who: usize) -> impl Bundle {
    let mut node = Node {
        position_type: PositionType::Absolute,
        top: px(0),
        bottom: px(0),
        width: percent(100),
        ..default()
    };
    // Both bars empty towards the outside of the screen.
    if who == 0 {
        node.right = px(0);
    } else {
        node.left = px(0);
    }
    (kind, node, BackgroundColor(color))
}

fn spawn(mut commands: Commands) {
    for who in 0..2 {
        let side = if who == 0 {
            AlignItems::FlexStart
        } else {
            AlignItems::FlexEnd
        };
        let mut column = Node {
            position_type: PositionType::Absolute,
            top: px(28),
            width: percent(42),
            flex_direction: FlexDirection::Column,
            align_items: side,
            row_gap: px(6),
            ..default()
        };
        if who == 0 {
            column.left = percent(3);
        } else {
            column.right = percent(3);
        }
        commands.spawn(column).with_children(|parent| {
            let frame = |height| {
                (
                    Node {
                        width: percent(100),
                        height: px(height),
                        border: UiRect::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(palette::IRON),
                    BorderColor::all(palette::GOLD),
                )
            };
            parent.spawn(frame(30.0)).with_children(|parent| {
                parent.spawn(bar(Bar::Trail(who), palette::EMBER, who));
                parent.spawn(bar(Bar::Health(who), palette::BLOOD, who));
            });
            parent.spawn(text(Label::Name(who), 22.0, palette::BONE));
            parent.spawn(text(Label::Combo(who), 34.0, palette::EMBER));
        });
        let mut meter = Node {
            position_type: PositionType::Absolute,
            bottom: px(28),
            width: percent(26),
            height: px(16),
            border: UiRect::all(px(2)),
            ..default()
        };
        if who == 0 {
            meter.left = percent(3);
        } else {
            meter.right = percent(3);
        }
        commands
            .spawn((
                meter,
                BackgroundColor(palette::IRON),
                BorderColor::all(palette::GOLD),
            ))
            .with_child(bar(Bar::Meter(who), palette::GOLD, who));
    }
    let centred = |top| Node {
        position_type: PositionType::Absolute,
        top,
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    };
    commands
        .spawn(centred(px(20)))
        .with_child(text(Label::Clock, 46.0, palette::BONE));
    commands.spawn(centred(percent(32))).with_child(text(
        Label::Announcement,
        72.0,
        palette::EMBER,
    ));
}

fn update_bars(fight: Res<Match>, time: Res<Time>, mut bars: Query<(&Bar, &mut Node)>) {
    for (bar, mut node) in &mut bars {
        let fraction = |who: usize| {
            fight.sim.state.fighters[who].health as f32 / fight.sim.defs[who].health as f32
        };
        let value = match *bar {
            Bar::Health(who) => fraction(who) * 100.0,
            Bar::Meter(who) => {
                fight.sim.state.fighters[who].meter as f32 / MAX_METER as f32 * 100.0
            }
            Bar::Trail(who) => {
                let Val::Percent(shown) = node.width else {
                    continue;
                };
                let target = fraction(who) * 100.0;
                // Waits for the end of the combo.
                if target > shown || !fight.sim.state.fighters[who].stunned() {
                    (shown - 45.0 * time.delta_secs()).max(target)
                } else {
                    shown
                }
            }
        };
        node.width = percent(value);
    }
}

fn update_labels(fight: Res<Match>, pause: Res<Pause>, mut labels: Query<(&Label, &mut Text)>) {
    let state = &fight.sim.state;
    let name = |who: usize| fight.sim.defs[who].name.as_str();
    for (label, mut text) in &mut labels {
        let value = match *label {
            Label::Clock => state.clock.div_ceil(FPS).to_string(),
            Label::Name(who) => format!("{}  {}", name(who), "I".repeat(state.wins[who].into())),
            Label::Combo(who) => match state.fighters[1 - who].combo_hits {
                hits @ 2.. => format!("{hits} hits"),
                _ => String::new(),
            },
            Label::Announcement if pause.0 => "Paused".into(),
            Label::Announcement => match state.phase {
                Phase::Intro => format!("Round {}", state.round),
                Phase::Fight if state.phase_frame < 40 => "Fight".into(),
                Phase::Fight => String::new(),
                Phase::RoundOver(Some(who)) => format!("{} takes the round", name(who)),
                Phase::RoundOver(None) | Phase::MatchOver(None) => "Draw".into(),
                Phase::Judgment(_) => "Pass judgment".into(),
                Phase::MatchOver(Some(who)) => format!("{} wins", name(who)),
            },
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
