//! MaLiLib's optional throttling for Item Scroller's own remote slot clicks.
use super::{Game, Screen};
use atlas_client::hud::HudBatch;
use atlas_protocol::packets::play::{ContainerClick, Serverbound};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct State {
    buffering: bool,
    queue: VecDeque<ContainerClick>,
}

impl Game<'_> {
    pub(super) fn item_scroller_buffer_clicks<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let state = &mut self.atlas_ports.item_scroller;
        let was = state.clicks.buffering;
        state.clicks.buffering = self.remote.is_some()
            && self.screen == Screen::Inventory
            && state.config.general("rateLimitClickPackets");
        let result = f(self);
        self.atlas_ports.item_scroller.clicks.buffering = was;
        result
    }

    pub(in crate::game) fn atlas_item_scroller_blocks_other_clicks(&self) -> bool {
        let state = &self.atlas_ports.item_scroller.clicks;
        self.screen == Screen::Inventory && !state.buffering && !state.queue.is_empty()
    }

    pub(in crate::game) fn atlas_item_scroller_click_packet(&mut self, click: ContainerClick) {
        let state = &mut self.atlas_ports.item_scroller.clicks;
        if state.buffering {
            state.queue.push_back(click);
        } else {
            self.send(Serverbound::ContainerClick(click));
        }
    }

    pub(in crate::game) fn atlas_item_scroller_clear_clicks(&mut self) {
        self.atlas_ports.item_scroller.clicks.queue.clear();
    }

    pub(super) fn item_scroller_flush_clicks(&mut self) {
        if self.atlas_ports.item_scroller.clicks.queue.is_empty() {
            return;
        }
        if self.screen != Screen::Inventory || self.remote.is_none() {
            self.atlas_item_scroller_clear_clicks();
            return;
        }
        let id = self.remote_menu_id();
        let limit = self
            .atlas_ports
            .item_scroller
            .config
            .number("packetRateLimit") as usize;
        for _ in 0..limit {
            let Some(click) = self.atlas_ports.item_scroller.clicks.queue.pop_front() else {
                break;
            };
            if click.container != id {
                self.atlas_item_scroller_clear_clicks();
                break;
            }
            self.send(Serverbound::ContainerClick(click));
        }
    }

    pub(super) fn item_scroller_render_clicks(&self, batch: &mut HudBatch) {
        let pending = self.atlas_ports.item_scroller.clicks.queue.len();
        if pending != 0 {
            batch.text(
                &self.gui.atlas,
                &format!("Buffered slot clicks: {pending}"),
                10.0,
                10.0,
                0xFFD0_D0D0,
                false,
            );
        }
    }
}
