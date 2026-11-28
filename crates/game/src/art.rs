//! Loading the generated sprite sheets and turning sprite ids into Bevy
//! sprites.

use bevy::prelude::*;
use shared as sh;
use shared::atlas::{
    ground_index, guest_index, object_index, staff_index, GROUND_COLS, OBJECT_CELL, OBJECT_COLS,
    PEOPLE_CELL_H, PEOPLE_CELL_W, PEOPLE_COLS, TILE_H, TILE_W,
};

/// Every texture and atlas layout the renderer needs, loaded once at startup.
#[derive(Resource)]
pub struct Art {
    pub ground_image: Handle<Image>,
    pub ground_layout: Handle<TextureAtlasLayout>,
    pub object_image: Handle<Image>,
    pub object_layout: Handle<TextureAtlasLayout>,
    pub people_image: Handle<Image>,
    pub people_layout: Handle<TextureAtlasLayout>,
}

impl Art {
    fn atlas_sprite(
        image: &Handle<Image>,
        layout: &Handle<TextureAtlasLayout>,
        index: u32,
    ) -> Sprite {
        Sprite::from_atlas_image(
            image.clone(),
            TextureAtlas {
                layout: layout.clone(),
                index: index as usize,
            },
        )
    }

    /// A 64x32 diamond of ground.
    pub fn ground_sprite(&self, ground: sh::GroundSprite) -> Sprite {
        let mut sprite = Self::atlas_sprite(
            &self.ground_image,
            &self.ground_layout,
            ground_index(ground),
        );
        sprite.custom_size = Some(Vec2::new(TILE_W as f32, TILE_H as f32));
        sprite
    }

    /// A static object, anchored on its base so it stands on the tile.
    pub fn object_sprite(&self, object: sh::ObjectSprite) -> Option<Sprite> {
        let index = object_index(object)?;
        let mut sprite = Self::atlas_sprite(&self.object_image, &self.object_layout, index);
        sprite.custom_size = Some(Vec2::splat(OBJECT_CELL as f32));
        Some(sprite)
    }

    /// A guest or staff frame from the people sheet.
    pub fn person_sprite(&self, cell: u32) -> Sprite {
        let mut sprite = Self::atlas_sprite(&self.people_image, &self.people_layout, cell);
        sprite.custom_size = Some(Vec2::new(PEOPLE_CELL_W as f32, PEOPLE_CELL_H as f32));
        sprite
    }

    pub fn guest_cell(&self, guest: &sim::Guest) -> u32 {
        guest_index(guest.shirt, guest.dir, guest.anim)
    }

    pub fn staff_cell(&self, staff: &sim::StaffMember) -> u32 {
        staff_index(staff.kind, staff.dir, staff.anim)
    }
}

pub fn load_art(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let ground_image = assets.load(sh::atlas::GROUND_SHEET);
    let object_image = assets.load(sh::atlas::OBJECT_SHEET);
    let people_image = assets.load(sh::atlas::PEOPLE_SHEET);

    let ground_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(TILE_W, TILE_H),
        GROUND_COLS,
        1,
        None,
        None,
    ));
    let object_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(OBJECT_CELL),
        OBJECT_COLS,
        3,
        None,
        None,
    ));
    let people_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(PEOPLE_CELL_W, PEOPLE_CELL_H),
        PEOPLE_COLS,
        8,
        None,
        None,
    ));

    commands.insert_resource(Art {
        ground_image,
        ground_layout,
        object_image,
        object_layout,
        people_image,
        people_layout,
    });
}
