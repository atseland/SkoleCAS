//! Kommandoene for innstillinger, egenskaper, eksport og eksamensmodus.

use crate::errors::Reason;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Message;
use skolecas_expr::msg;

use crate::export::ImageRequest;
use crate::{AppSettings, DocSettings, ExamEventKind, Host, PropsPatch, ViewUpdate};

const COMMANDS: [&str; 15] = [
    "app_settings",
    "set_app_settings",
    "set_settings",
    "view_state",
    "set_view_state",
    "object_props",
    "set_props",
    "move_slider",
    "render_svg",
    "exam_start",
    "exam_status",
    "exam_event",
    "exam_end",
    "exam_summary",
    "exam_log_seen",
];

pub(crate) fn handles(command: &str) -> bool {
    COMMANDS.contains(&command)
}

fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

fn reply(value: impl Serialize) -> Result<Value, Message> {
    serde_json::to_value(value).map_err(Reason::reason)
}

#[derive(Deserialize)]
struct NewAppSettings {
    settings: AppSettings,
}

#[derive(Deserialize)]
struct NewSettings {
    settings: DocSettings,
}

#[derive(Deserialize)]
struct Update {
    update: ViewUpdate,
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<u64>,
}

#[derive(Deserialize)]
struct SetProps {
    ids: Vec<u64>,
    patch: PropsPatch,
}

#[derive(Deserialize)]
struct MoveSlider {
    id: u64,
    x: f64,
    y: f64,
    gesture: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    block_paste: bool,
    #[serde(default)]
    utc_offset_minutes: i32,
}

#[derive(Deserialize)]
struct Event {
    kind: ExamEventKind,
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "app_settings" => reply(host.app_settings()),
        "set_app_settings" => {
            reply(host.set_app_settings(arguments::<NewAppSettings>(args)?.settings)?)
        }
        "set_settings" => {
            host.session.set_settings(arguments::<NewSettings>(args)?.settings);
            reply(host.session.settings())
        }
        "view_state" => reply(host.session.view_state()),
        "set_view_state" => reply(host.session.set_view_state(arguments::<Update>(args)?.update)),
        "object_props" => reply(host.session.object_props(&arguments::<Ids>(args)?.ids)),
        "set_props" => {
            let a: SetProps = arguments(args)?;
            reply(host.session.set_props(&a.ids, &a.patch))
        }
        "move_slider" => {
            let a: MoveSlider = arguments(args)?;
            reply(host.session.move_slider(a.id, a.x, a.y, a.gesture))
        }
        "render_svg" => reply(host.session.export_svg(&arguments::<ImageRequest>(args)?)?),
        "exam_start" => {
            let a: Start = arguments(args)?;
            reply(host.start_exam(a.block_paste, a.utc_offset_minutes)?)
        }
        "exam_status" => reply(host.exam_status()),
        "exam_event" => reply(host.exam_event(arguments::<Event>(args)?.kind)),
        "exam_end" => reply(host.end_exam()?),
        "exam_summary" => reply(host.exam_summary()),
        "exam_log_seen" => {
            host.exam_log_seen();
            reply(host.exam_status())
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
