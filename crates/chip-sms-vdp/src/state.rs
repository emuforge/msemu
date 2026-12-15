//! Savestates.

use forge_state::{StateIo, Stateful, state_struct};

use crate::{
    Column, MAX_HEIGHT, Model, SHOWN_FULL, SHOWN_SHRUNK, SHOWN_WINDOW, VRAM_SIZE, Vdp, Video, WIDTH,
};

state_struct!(Column { planes, attr });

/// The version of the `SVDP` section.
const VERSION: u32 = 1;

impl Stateful for Vdp {
    /// The `SVDP` section: which chip and standard it is (they have to be the same), the hardware,
    /// where it is in the frame, the picture being drawn, and how the shown one was made from it.
    ///
    /// The shown picture is made again from the drawn one when the state is loaded. After the
    /// picture's last line that is the same picture; a state saved in the middle of the picture
    /// shows its lines of the new frame over the old until that frame is finished.
    ///
    /// Saving does not catch up: the same moment gives the same state only after
    /// [`Vdp::run_to`].
    fn state(&mut self, io: &mut StateIo) {
        // Writes that wait for the drawing are not saved: a save puts them in memory first, by
        // drawing up to the last of them, and a load drops them.
        if io.loading() {
            self.queue = crate::Writes::default();
        } else if let Some(last) = self.queue.last_time() {
            self.catch_up(last);
        }
        io.section(*b"SVDP", VERSION, |io, _| {
            let mut kind = [self.model as u8, u8::from(self.video == Video::Pal)];
            kind.state(io);
            if io.loading() && kind != [self.model as u8, u8::from(self.video == Video::Pal)] {
                io.fail("the state is of another VDP or video standard");
                return;
            }
            let Vdp {
                model: _,
                video: _,
                sms_mode,
                vram,
                cram,
                regs,
                frame_int,
                frame_flag,
                line_flag,
                overflow,
                collision,
                fifth_number,
                overflow_pending,
                pending_number,
                second,
                address,
                code,
                buffer,
                cram_latch,
                line_counter,
                h_latch,
                scroll_x,
                scroll_y,
                time,
                line: _,
                dot: _,
                columns,
                sprites,
                hits,
                sprites_dirty: _,
                // Empty here: flushed on save, cleared on load above.
                queue: _,
                drawing,
                finished: _,
                shown_kind,
                shown_active,
                shown_backdrop,
                no_sprite_limit: _,
            } = self;
            sms_mode.state(io);
            io.bytes(&mut vram[..]);
            cram.state(io);
            regs.state(io);
            frame_int.state(io);
            frame_flag.state(io);
            line_flag.state(io);
            overflow.state(io);
            collision.state(io);
            fifth_number.state(io);
            overflow_pending.state(io);
            pending_number.state(io);
            second.state(io);
            address.state(io);
            code.state(io);
            buffer.state(io);
            cram_latch.state(io);
            line_counter.state(io);
            h_latch.state(io);
            scroll_x.state(io);
            scroll_y.state(io);
            time.state(io);
            columns.state(io);
            io.bytes(&mut sprites[..]);
            hits.state(io);
            for pixel in drawing.iter_mut() {
                pixel.state(io);
            }
            shown_kind.state(io);
            shown_active.state(io);
            shown_backdrop.state(io);
            if io.loading() {
                if io.failed().is_some() {
                    return;
                }
                if !self.is_sane() {
                    io.fail("the VDP has values that it cannot have");
                    return;
                }
                self.sprites_dirty = self.sprites.iter().any(|&s| s != 0) || self.hits != [0; 4];
                self.place();
                self.make_shown();
            }
        });
    }
}

impl Vdp {
    /// Whether loaded values are ones that it can have.
    fn is_sane(&self) -> bool {
        let colours = |c: &u16| *c <= 0x0FFF;
        let shown = match self.shown_kind {
            SHOWN_FULL => [192, 224, 240].contains(&self.shown_active),
            SHOWN_WINDOW => self.model == Model::GameGear,
            SHOWN_SHRUNK => self.model == Model::GameGear,
            _ => false,
        };
        shown
            && usize::from(self.shown_active) <= MAX_HEIGHT
            && self.shown_active >= 192
            && self.cram.iter().all(colours)
            && self.drawing.iter().all(colours)
            && self.shown_backdrop <= 0x0FFF
            && usize::from(self.address) < VRAM_SIZE
            && self.code < 4
            && self.fifth_number < 32
            && self.pending_number < 32
            && self.time.is_multiple_of(2)
            && self.sprites.iter().all(|&s| s < 16)
            && self.drawing.len() == WIDTH * MAX_HEIGHT
    }
}
