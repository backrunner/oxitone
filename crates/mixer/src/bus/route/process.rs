//! Preallocated routing deliveries after the owner's fader. All destinations follow the source.
use super::super::Bus;

pub(in crate::bus) fn deliver(buses: &mut [Bus], source: usize, frames: usize) {
    for insert in 0..buses[source].inserts.len() {
        for output in 0..buses[source].inserts[insert].outputs.len() {
            let dest = buses[source].inserts[insert].outputs[output].dest_index;
            debug_assert!(dest > source);
            let (head, tail) = buses.split_at_mut(dest);
            let bus = &mut head[source];
            let route = &mut bus.inserts[insert].outputs[output];
            let dest = if tail[0].is_master {
                &mut bus.input
            } else {
                &mut tail[0].input
            };
            dest.add_delayed(
                &mut route.route_delay,
                &route.aligned[0],
                &route.aligned[1],
                1.0,
                frames,
            );
        }
    }
    for index in 0..buses[source].input_sends.len() {
        let dest = buses[source].input_sends[index].dest_index;
        debug_assert!(dest > source);
        let (head, tail) = buses.split_at_mut(dest);
        let bus = &mut head[source];
        let send = &mut bus.input_sends[index];
        let target = &mut tail[0].inserts[send.insert_index].inputs[send.input_index].incoming;
        target.add_delayed(&mut send.delay, &bus.out_l, &bus.out_r, 1.0, frames);
    }
}

pub(in crate::bus) fn reset(bus: &mut Bus) {
    bus.input_delay.reset();
    for send in &mut bus.input_sends {
        send.delay.reset();
    }
    for slot in &mut bus.inserts {
        for input in &mut slot.inputs {
            input.delay.reset();
        }
        if let Some(sc) = &mut slot.sidechain {
            sc.delay.reset();
        }
        for output in &mut slot.outputs {
            output.catchup.reset();
            output.route_delay.reset();
            for channel in &mut output.aligned {
                channel.fill(0.);
            }
        }
    }
}
