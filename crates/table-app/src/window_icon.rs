//! Sets the small title-bar icon and the taskbar icon on both Windows windows.

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::WindowCreated;
use bevy::winit::WINIT_WINDOWS;
use winit::dpi::PhysicalSize;
use winit::platform::windows::{IconExtWindows, WindowExtWindows};
use winit::window::Icon;

pub(crate) fn apply(mut created: MessageReader<WindowCreated>, _main_thread: NonSendMarker) {
    WINIT_WINDOWS.with_borrow(|windows| {
        for event in created.read() {
            if let Some(window) = windows.get_window(event.window) {
                window
                    .set_window_icon(Icon::from_resource(1, Some(PhysicalSize::new(16, 16))).ok());
                window.set_taskbar_icon(Icon::from_resource(1, None).ok());
            }
        }
    });
}
