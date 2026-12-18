//! Windows: Xbox (and other XInput) controllers.
//!
//! XInput only knows four coarse levels and does not say which product is
//! in a slot. Wired pads are skipped: XInput reports no level for them, and
//! the virtual pads created by Steam Input / DS4Windows show up as wired
//! XInput devices, which would duplicate the real PlayStation pad.

use std::collections::HashSet;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::UI::Input::XboxController::{
    BATTERY_DEVTYPE_GAMEPAD, BATTERY_LEVEL_EMPTY, BATTERY_LEVEL_FULL, BATTERY_LEVEL_LOW,
    BATTERY_LEVEL_MEDIUM, BATTERY_TYPE_ALKALINE, BATTERY_TYPE_NIMH, XINPUT_BATTERY_INFORMATION, XINPUT_STATE,
    XInputGetBatteryInformation, XInputGetState,
};

use super::Backend;
use crate::model::{Charge, Connection, Controller, Family};

const MAX_SLOTS: u32 = 4;

pub struct XInputBackend;

impl Backend for XInputBackend {
    fn name(&self) -> &'static str {
        "xinput"
    }

    fn poll(&mut self, seen: &mut HashSet<String>, out: &mut Vec<Controller>) {
        for slot in 0..MAX_SLOTS {
            let mut state = XINPUT_STATE::default();
            if unsafe { XInputGetState(slot, &mut state) } != ERROR_SUCCESS.0 {
                continue;
            }
            let mut info = XINPUT_BATTERY_INFORMATION::default();
            if unsafe { XInputGetBatteryInformation(slot, BATTERY_DEVTYPE_GAMEPAD, &mut info) }
                != ERROR_SUCCESS.0
            {
                continue;
            }
            if info.BatteryType != BATTERY_TYPE_ALKALINE && info.BatteryType != BATTERY_TYPE_NIMH {
                continue;
            }
            let percent = match info.BatteryLevel {
                BATTERY_LEVEL_EMPTY => 5,
                BATTERY_LEVEL_LOW => 25,
                BATTERY_LEVEL_MEDIUM => 60,
                BATTERY_LEVEL_FULL => 100,
                _ => continue,
            };
            let key = format!("xinput{slot}");
            if !seen.insert(key.clone()) {
                continue;
            }
            out.push(Controller {
                key,
                name: format!("Xbox Controller {}", slot + 1),
                family: Family::Xbox,
                connection: Connection::Wireless,
                percent: Some(percent),
                approximate: true,
                charge: Charge::Discharging,
                source: "xinput",
            });
        }
    }
}
