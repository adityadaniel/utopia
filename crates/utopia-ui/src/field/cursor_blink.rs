use std::time::{Duration, Instant};

use super::BLINK_INTERVAL;
use crate::motion::ease_in_out_sine;
use crate::theme::{VIM_CURSOR_BLINKS, VIM_CURSOR_FADE, VIM_CURSOR_HIDDEN, VIM_CURSOR_SOLID};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wake {
    NextFrame,
    After(Duration),
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub opacity: f32,
    pub wake: Wake,
}

impl Fade {
    pub const SOLID: Fade = Fade {
        opacity: 1.,
        wake: Wake::Never,
    };

    fn held(opacity: f32, until: Duration, now: Duration) -> Fade {
        Fade {
            opacity,
            wake: Wake::After(until - now),
        }
    }

    fn ramp(opacity: f32) -> Fade {
        Fade {
            opacity,
            wake: Wake::NextFrame,
        }
    }
}

pub fn period() -> Duration {
    VIM_CURSOR_FADE * 2 + VIM_CURSOR_HIDDEN + VIM_CURSOR_SOLID
}

pub fn fade_at(since_move: Duration, reduce_motion: bool) -> Fade {
    if since_move < BLINK_INTERVAL {
        return Fade::held(1., BLINK_INTERVAL, since_move);
    }
    let blinking = since_move - BLINK_INTERVAL;
    let period = period();
    if blinking >= period * VIM_CURSOR_BLINKS {
        return Fade::SOLID;
    }
    let cycles = (blinking.as_nanos() / period.as_nanos()) as u32;
    let p = blinking - period * cycles;
    let out_end = VIM_CURSOR_FADE;
    let hidden_end = out_end + VIM_CURSOR_HIDDEN;
    let in_end = hidden_end + VIM_CURSOR_FADE;
    if reduce_motion {
        let off = VIM_CURSOR_FADE / 2;
        let on = hidden_end + VIM_CURSOR_FADE / 2;
        return if p < off {
            Fade::held(1., off, p)
        } else if p < on {
            Fade::held(0., on, p)
        } else {
            Fade::held(1., period, p)
        };
    }
    let progress = |from: Duration| (p - from).as_secs_f32() / VIM_CURSOR_FADE.as_secs_f32();
    if p < out_end {
        Fade::ramp(1. - ease_in_out_sine(progress(Duration::ZERO)))
    } else if p < hidden_end {
        Fade::held(0., hidden_end, p)
    } else if p < in_end {
        Fade::ramp(ease_in_out_sine(progress(hidden_end)))
    } else {
        Fade::held(1., period, p)
    }
}

#[derive(Debug, Default)]
pub struct CursorBlink {
    since: Option<Instant>,
    alarm: Option<Instant>,
    painted: Option<Fade>,
}

impl CursorBlink {
    pub fn restart(&mut self) {
        self.since = None;
        self.alarm = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn painted(&self) -> Option<Fade> {
        self.painted
    }

    pub fn sample(
        &mut self,
        now: Instant,
        live: bool,
        reduce_motion: impl FnOnce() -> bool,
    ) -> Fade {
        let fade = if live {
            let since = *self.since.get_or_insert(now);
            let elapsed = now.saturating_duration_since(since);
            fade_at(elapsed, elapsed >= BLINK_INTERVAL && reduce_motion())
        } else {
            self.restart();
            Fade::SOLID
        };
        self.painted = Some(fade);
        fade
    }

    pub fn arm(&mut self, at: Instant) -> bool {
        if self.alarm == Some(at) {
            return false;
        }
        self.alarm = Some(at);
        true
    }

    pub fn ring(&mut self, at: Instant) -> bool {
        if self.alarm != Some(at) {
            return false;
        }
        self.alarm = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn cycle_start() -> Duration {
        BLINK_INTERVAL
    }

    #[test]
    fn the_cycle_is_two_bar_blink_intervals_long() {
        assert_eq!(period(), BLINK_INTERVAL * 2);
    }

    #[test]
    fn solid_through_the_hold_after_a_move_then_wakes_once_at_its_end() {
        for t in [0, 1, 250, 499] {
            assert_eq!(
                fade_at(ms(t), false),
                Fade {
                    opacity: 1.,
                    wake: Wake::After(BLINK_INTERVAL - ms(t))
                }
            );
        }
    }

    #[test]
    fn frames_are_asked_for_only_strictly_inside_a_ramp() {
        let out_end = VIM_CURSOR_FADE;
        let hidden_end = out_end + VIM_CURSOR_HIDDEN;
        let in_end = hidden_end + VIM_CURSOR_FADE;
        let mut t = Duration::ZERO;
        while t < BLINK_INTERVAL + period() * VIM_CURSOR_BLINKS + period() {
            let f = fade_at(t, false);
            let on_ramp =
                t >= cycle_start() && t < cycle_start() + period() * VIM_CURSOR_BLINKS && {
                    let p = (t - cycle_start()).as_nanos() % period().as_nanos();
                    let p = Duration::from_nanos(p as u64);
                    p < out_end || (p >= hidden_end && p < in_end)
                };
            assert_eq!(f.wake == Wake::NextFrame, on_ramp, "at {t:?}: {f:?}");
            if !on_ramp {
                assert!(f.opacity == 0. || f.opacity == 1., "at {t:?}: {f:?}");
            }
            t += ms(5);
        }
    }

    #[test]
    fn ramps_are_monotone_and_reach_both_extremes() {
        let start = cycle_start();
        let mut last = 1.;
        let mut t = start;
        while t < start + VIM_CURSOR_FADE + VIM_CURSOR_HIDDEN {
            let o = fade_at(t, false).opacity;
            assert!(o <= last, "fade-out rises at {t:?}: {o} after {last}");
            assert!((0. ..=1.).contains(&o));
            last = o;
            t += ms(1);
        }
        assert_eq!(last, 0., "the fade-out ends hidden");
        while t < start + period() {
            let o = fade_at(t, false).opacity;
            assert!(o >= last, "fade-in falls at {t:?}: {o} after {last}");
            last = o;
            t += ms(1);
        }
        assert_eq!(last, 1., "the fade-in ends fully solid");
        assert_eq!(fade_at(start, false).opacity, 1.);
        let mid_out = fade_at(start + VIM_CURSOR_FADE / 2, false).opacity;
        assert!((mid_out - 0.5).abs() < 0.01, "{mid_out}");
    }

    #[test]
    fn hidden_only_briefly_and_mostly_visible() {
        let start = cycle_start();
        let (mut hidden, mut under_half) = (Duration::ZERO, Duration::ZERO);
        let mut t = start;
        while t < start + period() {
            let o = fade_at(t, false).opacity;
            if o == 0. {
                hidden += ms(1);
            }
            if o < 0.5 {
                under_half += ms(1);
            }
            t += ms(1);
        }
        assert!(hidden <= VIM_CURSOR_HIDDEN + ms(1), "{hidden:?}");
        assert!(under_half < period() / 2, "{under_half:?}");
    }

    #[test]
    fn rests_solid_after_the_last_blink() {
        let end = BLINK_INTERVAL + period() * VIM_CURSOR_BLINKS;
        assert_eq!(fade_at(end - ms(1), false).opacity, 1.);
        assert_eq!(fade_at(end - ms(1), false).wake, Wake::After(ms(1)));
        assert_eq!(fade_at(end, false), Fade::SOLID);
        assert_eq!(fade_at(end + ms(60_000), false), Fade::SOLID);
        assert_eq!(fade_at(end, true), Fade::SOLID);
    }

    #[test]
    fn reduce_motion_snaps_at_the_ramp_midpoints_and_asks_for_no_frames() {
        let start = cycle_start();
        let off = start + VIM_CURSOR_FADE / 2;
        let on = start + VIM_CURSOR_FADE + VIM_CURSOR_HIDDEN + VIM_CURSOR_FADE / 2;
        assert_eq!(
            fade_at(start, true),
            Fade {
                opacity: 1.,
                wake: Wake::After(off - start)
            }
        );
        assert_eq!(
            fade_at(off, true),
            Fade {
                opacity: 0.,
                wake: Wake::After(on - off)
            }
        );
        assert_eq!(
            fade_at(on, true),
            Fade {
                opacity: 1.,
                wake: Wake::After(start + period() - on)
            }
        );
        let mut t = Duration::ZERO;
        while t < BLINK_INTERVAL + period() * (VIM_CURSOR_BLINKS + 1) {
            let f = fade_at(t, true);
            assert_ne!(f.wake, Wake::NextFrame, "at {t:?}");
            assert!(f.opacity == 0. || f.opacity == 1.);
            t += ms(5);
        }
    }

    #[test]
    fn a_move_restarts_the_hold_and_an_idle_or_unfocused_cursor_is_solid() {
        let t0 = Instant::now();
        let mut b = CursorBlink::default();
        assert_eq!(b.painted(), None);
        let f = b.sample(t0, true, || unreachable!("no fade during the hold"));
        assert_eq!(f.opacity, 1.);
        let mid = t0 + BLINK_INTERVAL + VIM_CURSOR_FADE / 2;
        let f = b.sample(mid, true, || false);
        assert!(f.opacity < 1. && f.wake == Wake::NextFrame);
        b.restart();
        assert_eq!(b.sample(mid, true, || false).opacity, 1.);
        let later = mid + BLINK_INTERVAL + VIM_CURSOR_FADE / 2;
        assert!(b.sample(later, true, || false).opacity < 1.);
        assert_eq!(b.sample(later, false, || false), Fade::SOLID);
        assert_eq!(b.painted(), Some(Fade::SOLID));
        let f = b.sample(later, true, || false);
        assert_eq!(f.opacity, 1., "back from an inactive window starts a hold");
        b.clear();
        assert_eq!(b.painted(), None);
    }

    #[test]
    fn one_alarm_per_stretch_and_a_restart_silences_it() {
        let t0 = Instant::now();
        let mut b = CursorBlink::default();
        let at = t0 + BLINK_INTERVAL;
        assert!(b.arm(at));
        assert!(
            !b.arm(at),
            "a repaint during the same hold arms nothing new"
        );
        assert!(b.ring(at));
        assert!(!b.ring(at));
        assert!(b.arm(at));
        b.restart();
        assert!(!b.ring(at), "a keystroke made the pending wake stale");
    }
}
