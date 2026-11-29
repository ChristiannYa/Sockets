use crate::sim::consts::player;
use godot::prelude::{GodotClass, godot_api};

#[derive(GodotClass)]
#[class(base = Object, no_init)]
pub struct PlayerConsts;

#[rustfmt::skip]
#[godot_api]
impl PlayerConsts {
    #[func] fn gravity() -> f32 { player::GRAVITY }
    #[func] fn height() -> f32 { player::HEIGHT }
    #[func] fn radius() -> f32 { player::RADIUS }
    #[func] fn diam() -> f32 { player::DIAM }

    #[func] fn speed() -> f32 { player::SPEED }
    #[func] fn decc() -> f32 { player::DECC }
    #[func] fn jump_vel() -> f32 { player::JUMP_VEL }
    #[func] fn crouch_speed() -> f32 { player::CROUCH_SPEED }
    #[func] fn crouch_height() -> f32 { player::CROUCH_HEIGHT }
}
