//! Segment boundaries for offline signal inspection. Normal renderers specialize to the no-op observer.
use super::RenderGraph;
use crate::channel::ChannelNode;
use oxitone_transport::event::ScheduledEvent;

pub(crate) trait Observer {
    fn offset(&mut self, _offset: usize) {}
    fn event(&mut self, _frame: u64, _event: &ScheduledEvent) {}
    fn instruments(&mut self, _first: usize, _channels: &[ChannelNode], _frames: usize) {}
    fn clip(&mut self, _index: usize, _left: &[f32], _right: &[f32]) {}
    fn output(&mut self, _graph: &RenderGraph, _left: &[f32], _right: &[f32]) {}
}

impl Observer for () {}
