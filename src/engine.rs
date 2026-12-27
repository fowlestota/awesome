//! Plays a [`Game`] in a window.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as Typed, KeyCode, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Window, WindowId};

use crate::game::{
    self, Action, Axis, Binding, Collider as Shape, Comparison, Condition, Game, Key, Mode, Piece,
    Scene, Sprite, Target, Text, Timer, Touch, TouchKind, Value, When,
};
use crate::renderer::{Camera, Canvas, Color, Filter, Layer, Painter, Renderer, TextureId};

/// Screen pixels per sprite pixel.
const PIXEL_SCALE: f32 = 3.0;
/// For games that don't choose one.
const BACKGROUND: Color = Color::hex(0x1b1740);
/// Amounts in a game file are per tick, with this many ticks a second.
const TICKS_PER_SECOND: f32 = 60.0;
/// The most time one update covers, so a stall doesn't teleport everything.
const MAX_DT: f32 = 0.1;

struct Position(Vec2);

/// The solid parts of an entity. `move ... by` can't push them into another's.
#[derive(Clone)]
struct Collider {
    boxes: Vec<Solid>,
}

/// A box, with its center placed relative to its entity's position.
#[derive(Clone, Copy)]
struct Solid {
    offset: Vec2,
    half: Vec2,
}

/// Overlaps this small are rounding errors between touching boxes.
const SLOP: f32 = 0.001;

/// How much of `by` a box at `from` can travel along `axis` (0 for x, 1 for y)
/// before it hits the box at `other`. `half` is half the size of each.
fn sweep(from: Vec2, half: Vec2, other: Vec2, other_half: Vec2, axis: usize, by: f32) -> f32 {
    let reach = half + other_half;
    let offset = other - from;
    // Boxes that don't line up on the other axis pass each other.
    if offset[1 - axis].abs() >= reach[1 - axis] - SLOP {
        return by;
    }
    // The distance to contact, measured in the direction of travel. It's
    // negative for a box behind, or one already overlapping, which may leave.
    let gap = offset[axis] * by.signum() - reach[axis];
    if gap < -SLOP {
        by
    } else {
        by.signum() * by.abs().min(gap.max(0.0))
    }
}

struct Image {
    /// Which of the game's sprites; see [`sprites`].
    sprite: usize,
    size: Vec2,
}

struct Tiles {
    /// Where the center of each tile goes, relative to the entity's position,
    /// and which sprite it is.
    placed: Vec<(Vec2, usize)>,
    size: Vec2,
}

/// The size of the area that counts as touching the entity.
struct Bounds(Vec2);

struct Reaction {
    touch: Touch,
    /// Whether it was touched, with its condition met, last frame.
    active: bool,
}

struct Pinned;

/// Every picture a scene needs: each object's sprite or tiles, in order.
fn sprites(scene: &Scene) -> impl Iterator<Item = &Sprite> {
    scene.objects.iter().flat_map(|object| {
        let tiles = object.tilemap.iter().flat_map(|map| &map.tiles);
        object.sprite.iter().chain(tiles)
    })
}

fn upload(sprite: &Sprite, colors: &HashMap<char, u32>, painter: &mut Painter) -> TextureId {
    let rgba: Vec<u8> = sprite
        .pixels
        .iter()
        .flat_map(|pixel| match pixel {
            Some(name) => {
                let [_, r, g, b] = colors[name].to_be_bytes();
                [r, g, b, 255]
            }
            None => [0; 4],
        })
        .collect();
    let (width, height) = (sprite.width as u32, sprite.height as u32);
    painter.create_texture(width, height, &rgba, Filter::Nearest)
}

/// The values of the game's variables, which outlast scenes.
type Variables = Vec<f32>;

fn starting_values(game: &Game) -> Variables {
    game.variables
        .iter()
        .map(|variable| variable.value)
        .collect()
}

/// The keyboard, as of one frame.
#[derive(Default)]
struct Keys {
    /// Down at any point since the last frame.
    down: HashSet<Key>,
    /// Newly pressed since the last frame.
    pressed: HashSet<Key>,
}

/// The live state of the scene being played.
struct Stage {
    world: hecs::World,
    /// Every entity, back to front. The world itself keeps no order.
    order: Vec<hecs::Entity>,
    /// Emptied once it has run.
    on_start: Vec<Action>,
    /// Each with the time since it last went off.
    timers: Vec<(Timer, f32)>,
    bindings: Vec<Binding>,
    every_frame: Vec<Action>,
    /// The world position shown in the middle of the window.
    camera: Vec2,
    /// The scene to switch to, once an action has asked for one.
    next: Option<usize>,
}

impl Stage {
    fn new(game: &Game, index: usize) -> Self {
        let scene = &game.scenes[index];
        // Pictures are numbered across the whole game.
        let mut sprite: usize = game.scenes[..index]
            .iter()
            .map(|scene| sprites(scene).count())
            .sum();
        let mut world = hecs::World::new();
        let mut order = Vec::new();
        for object in &scene.objects {
            let mut builder = hecs::EntityBuilder::new();
            builder.add(Position(object.position.into()));
            if let Some(own) = &object.sprite {
                let size = Vec2::new(own.width as f32, own.height as f32);
                builder.add(Image { sprite, size });
                sprite += 1;
            }
            let mut boxes = Vec::new();
            if let Some(map) = &object.tilemap {
                // They're all the same size.
                let size = map.tiles.first().map_or(Vec2::ZERO, |tile| {
                    Vec2::new(tile.width as f32, tile.height as f32)
                });
                let placed: Vec<(Vec2, usize)> = map
                    .cells
                    .iter()
                    .enumerate()
                    .filter_map(|(i, cell)| {
                        let at = Vec2::new((i % map.width) as f32, (i / map.width) as f32);
                        Some(((at + 0.5) * size, sprite + (*cell)?))
                    })
                    .collect();
                if object.collider == Some(Shape::Tiles) {
                    boxes.extend(placed.iter().map(|&(offset, _)| Solid {
                        offset,
                        half: size / 2.0,
                    }));
                }
                builder.add(Tiles { placed, size });
                sprite += map.tiles.len();
            }
            if let Some(Shape::Box { width, height }) = object.collider {
                let half = Vec2::new(width, height) / 2.0;
                boxes.push(Solid { offset: half, half });
            }
            if !boxes.is_empty() {
                builder.add(Collider { boxes });
            }
            if let Some(size) = game::size(object) {
                builder.add(Bounds(size.into()));
            }
            if let Some(text) = &object.text {
                builder.add(text.clone());
            }
            if let Some(touch) = &object.touch {
                builder.add(Reaction {
                    touch: touch.clone(),
                    active: false,
                });
            }
            if object.pinned {
                builder.add(Pinned);
            }
            order.push(world.spawn(builder.build()));
        }
        Self {
            world,
            order,
            on_start: scene.on_start.clone(),
            timers: scene.timers.iter().map(|t| (t.clone(), 0.0)).collect(),
            bindings: scene.bindings.clone(),
            every_frame: scene.every_frame.clone(),
            camera: Vec2::ZERO,
            next: None,
        }
    }

    /// Whether there's anything to do each frame.
    fn is_animated(&self) -> bool {
        !self.bindings.is_empty()
            || !self.every_frame.is_empty()
            || !self.timers.is_empty()
            || self.world.query::<&Reaction>().iter().next().is_some()
    }

    /// Runs one frame's events, `dt` seconds after the last one. Returns the
    /// scene to switch to, if asked for.
    fn frame(&mut self, keys: &Keys, dt: f32, variables: &mut Variables) -> Option<usize> {
        // Anything that happens once moves by exactly the amounts given.
        let on_start = std::mem::take(&mut self.on_start);
        self.run(&on_start, 1.0, variables);

        // `when` blocks go first, so that whatever follows them, like a
        // camera, sees where they've moved things.
        let ticks = dt * TICKS_PER_SECOND;
        let bindings = std::mem::take(&mut self.bindings);
        for binding in &bindings {
            let happening = match binding.when {
                When::Held(key) => keys.down.contains(&key),
                When::Pressed(key) => keys.pressed.contains(&key),
                When::Is(condition) => self.met(condition, variables),
            };
            if happening {
                self.run(&binding.actions, ticks, variables);
            }
        }
        self.bindings = bindings;
        let every_frame = std::mem::take(&mut self.every_frame);
        self.run(&every_frame, ticks, variables);
        self.every_frame = every_frame;

        let mut timers = std::mem::take(&mut self.timers);
        for (timer, waited) in &mut timers {
            *waited += dt;
            while *waited >= timer.seconds {
                *waited -= timer.seconds;
                self.run(&timer.actions, 1.0, variables);
            }
        }
        self.timers = timers;

        for index in 0..self.order.len() {
            self.react(index, variables);
        }
        self.next
    }

    fn met(&mut self, condition: Condition, variables: &Variables) -> bool {
        let value = self.value(condition.value, variables);
        let actual = variables[condition.variable];
        match condition.comparison {
            Comparison::Equal => actual == value,
            Comparison::AtLeast => actual >= value,
            Comparison::AtMost => actual <= value,
        }
    }

    /// Runs an object's touch actions, if it has just been touched.
    fn react(&mut self, index: usize, variables: &mut Variables) {
        let entity = self.order[index];
        let Ok(touch) = self
            .world
            .get::<&Reaction>(entity)
            .map(|reaction| reaction.touch.clone())
        else {
            return;
        };
        let met = self.next.is_none()
            && self.touching(entity, self.order[touch.by])
            && touch
                .condition
                .is_none_or(|condition| self.met(condition, variables));
        let was = match self.world.query_one_mut::<&mut Reaction>(entity) {
            Ok(reaction) => std::mem::replace(&mut reaction.active, met),
            Err(_) => return,
        };
        if !met || was {
            return;
        }
        if touch.kind == TouchKind::Collectible {
            self.take(entity);
        }
        // These happen once, so amounts aren't spread over time.
        self.run(&touch.actions, 1.0, variables);
    }

    fn touching(&self, a: hecs::Entity, b: hecs::Entity) -> bool {
        let area = |entity| {
            let position = self.world.get::<&Position>(entity).ok()?.0;
            let size = self.world.get::<&Bounds>(entity).ok()?.0;
            Some((position, position + size))
        };
        let (Some((a_min, a_max)), Some((b_min, b_max))) = (area(a), area(b)) else {
            return false;
        };
        // Solid things can't overlap, so for two of them contact is enough.
        let solid = |entity| self.world.get::<&Collider>(entity).is_ok();
        let margin = if solid(a) && solid(b) { -SLOP } else { SLOP };
        (a_max - b_min).min(b_max - a_min).min_element() > margin
    }

    /// Removes everything about an entity but its position, which actions may
    /// still refer to.
    fn take(&mut self, entity: hecs::Entity) {
        // Each fails only if the entity never had it.
        let _ = self.world.remove_one::<Image>(entity);
        let _ = self.world.remove_one::<Tiles>(entity);
        let _ = self.world.remove_one::<Text>(entity);
        let _ = self.world.remove_one::<Collider>(entity);
        let _ = self.world.remove_one::<Bounds>(entity);
        let _ = self.world.remove_one::<Reaction>(entity);
    }

    /// Runs `actions` in order, moving by amounts `ticks` times over. Stops at
    /// a change of scene.
    fn run(&mut self, actions: &[Action], ticks: f32, variables: &mut Variables) {
        for &action in actions {
            if self.next.is_some() {
                return;
            }
            match action {
                Action::Move { target, mode, x, y } => {
                    let value = Vec2::new(self.value(x, variables), self.value(y, variables));
                    match mode {
                        // Placing something ignores what's in the way.
                        Mode::To => *self.position_mut(target) = value,
                        Mode::By => self.move_by(target, value * ticks),
                    }
                }
                Action::Set { variable, value } => {
                    variables[variable] = self.value(value, variables);
                }
                Action::Change { variable, by } => {
                    variables[variable] += self.value(by, variables);
                }
                Action::GoTo(scene) => self.next = Some(scene),
            }
        }
    }

    /// Moves `target`, stopping it at any collider in the way. The axes are
    /// taken one at a time, so that it can slide along a wall.
    fn move_by(&mut self, target: Target, by: Vec2) {
        let collider = match target {
            Target::Camera => None,
            Target::Object(index) => self
                .world
                .get::<&Collider>(self.order[index])
                .ok()
                .map(|collider| (self.order[index], (*collider).clone())),
        };
        let Some((entity, collider)) = collider else {
            *self.position_mut(target) += by;
            return;
        };
        for axis in [0, 1] {
            let from = *self.position_mut(target);
            let mut distance = by[axis];
            for (other, position, obstacle) in self
                .world
                .query_mut::<(hecs::Entity, &Position, &Collider)>()
            {
                if other == entity {
                    continue;
                }
                for mine in &collider.boxes {
                    for theirs in &obstacle.boxes {
                        if distance != 0.0 {
                            distance = sweep(
                                from + mine.offset,
                                mine.half,
                                position.0 + theirs.offset,
                                theirs.half,
                                axis,
                                distance,
                            );
                        }
                    }
                }
            }
            self.position_mut(target)[axis] += distance;
        }
    }

    fn value(&mut self, value: Value, variables: &Variables) -> f32 {
        match value {
            Value::Number(number) => number,
            Value::Property(target, Axis::X) => self.position_mut(target).x,
            Value::Property(target, Axis::Y) => self.position_mut(target).y,
            Value::Variable(index) => variables[index],
        }
    }

    fn position_mut(&mut self, target: Target) -> &mut Vec2 {
        match target {
            Target::Camera => &mut self.camera,
            Target::Object(index) => {
                let position = self
                    .world
                    .query_one_mut::<&mut Position>(self.order[index])
                    .expect("every object has a position");
                &mut position.0
            }
        }
    }

    /// Records the scene into `world`, seen through the camera, and `screen`,
    /// for pinned objects.
    fn draw(
        &self,
        world: &mut Canvas,
        screen: &mut Canvas,
        textures: &[TextureId],
        colors: &HashMap<char, u32>,
        variables: &Variables,
    ) {
        world.clear();
        screen.clear();
        for &entity in &self.order {
            let Ok(position) = self.world.get::<&Position>(entity) else {
                continue;
            };
            let canvas = if self.world.get::<&Pinned>(entity).is_ok() {
                &mut *screen
            } else {
                &mut *world
            };
            if let Ok(image) = self.world.get::<&Image>(entity) {
                let center = position.0 + image.size / 2.0;
                let texture = textures[image.sprite];
                canvas.sprite(texture, center, image.size, 0.0, Color::WHITE);
            }
            if let Ok(tiles) = self.world.get::<&Tiles>(entity) {
                for &(offset, sprite) in &tiles.placed {
                    let center = position.0 + offset;
                    canvas.sprite(textures[sprite], center, tiles.size, 0.0, Color::WHITE);
                }
            }
            if let Ok(text) = self.world.get::<&Text>(entity) {
                let color = Color::hex(colors[&text.color]);
                let content = fill_in(&text.content, variables);
                canvas.text(position.0, &content, text.size, color);
            }
        }
    }
}

/// Text with the values of its variables in place.
fn fill_in(pieces: &[Piece], variables: &Variables) -> String {
    let mut text = String::new();
    for piece in pieces {
        match piece {
            Piece::Literal(literal) => text.push_str(literal),
            Piece::Variable(index) => {
                // Adding zero turns -0 into 0.
                let value = variables[*index] + 0.0;
                let places = if value.fract() == 0.0 { 0 } else { 2 };
                write!(text, "{value:.places$}").expect("writing to a string works");
            }
        }
    }
    text
}

/// The letter or digit a key types, if it's one of those.
fn character(key: &Typed) -> Option<char> {
    let Typed::Character(text) = key else {
        return None;
    };
    let c = text.chars().next()?.to_ascii_lowercase();
    c.is_ascii_alphanumeric().then_some(c)
}

/// Seconds since `since`, which is brought up to now.
fn advance(since: &mut Instant) -> f32 {
    let now = Instant::now();
    let dt = (now - std::mem::replace(since, now)).as_secs_f32();
    dt.min(MAX_DT)
}

struct Running {
    window: Arc<Window>,
    renderer: Renderer,
    stage: Stage,
    textures: Vec<TextureId>,
    variables: Variables,
    world: Canvas,
    screen: Canvas,
    background: Color,
    held: HashSet<Key>,
    /// Keys pressed since the last frame, so that a quick tap isn't missed.
    tapped: HashSet<Key>,
    /// When the frame event last ran.
    frame_at: Instant,
}

impl Running {
    fn new(event_loop: &ActiveEventLoop, game: &Game) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title(&game.name)
            .with_inner_size(LogicalSize::new(640.0, 480.0));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let mut renderer = Renderer::new(window.clone())?;
        // All up front, so that changing scenes costs nothing.
        let textures = game
            .scenes
            .iter()
            .flat_map(sprites)
            .map(|sprite| upload(sprite, &game.colors, renderer.painter()))
            .collect();
        Ok(Self {
            window,
            renderer,
            stage: Stage::new(game, game.start),
            textures,
            variables: starting_values(game),
            world: Canvas::default(),
            screen: Canvas::default(),
            background: game.background.map_or(BACKGROUND, Color::hex),
            held: HashSet::new(),
            tapped: HashSet::new(),
            frame_at: Instant::now(),
        })
    }

    /// Moves the game on to the next frame. Returns whether that brought in a
    /// new scene.
    fn update(&mut self, game: &Game) -> bool {
        let dt = advance(&mut self.frame_at);
        let pressed = std::mem::take(&mut self.tapped);
        let down = self.held.union(&pressed).copied().collect();
        let keys = Keys { down, pressed };
        let next = self.stage.frame(&keys, dt, &mut self.variables);
        if let Some(scene) = next {
            self.stage = Stage::new(game, scene);
        }
        next.is_some()
    }

    /// Returns `false` if the window couldn't be drawn to just now.
    fn draw(&mut self, game: &Game) -> Result<bool, Box<dyn Error>> {
        self.stage.draw(
            &mut self.world,
            &mut self.screen,
            &self.textures,
            &game.colors,
            &self.variables,
        );
        let camera = Camera {
            center: self.stage.camera,
            zoom: PIXEL_SCALE,
        };
        // Puts the origin at the top left of the window.
        let pinned = Camera {
            center: self.renderer.size() / PIXEL_SCALE / 2.0,
            zoom: PIXEL_SCALE,
        };
        let layers = [
            Layer {
                camera,
                canvas: &self.world,
            },
            Layer {
                camera: pinned,
                canvas: &self.screen,
            },
        ];
        self.renderer.render(self.background, &layers)
    }
}

struct App {
    game: Game,
    running: Option<Running>,
    /// When to try again after failing to draw.
    retry_at: Option<Instant>,
    error: Option<Box<dyn Error>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match Running::new(event_loop, &self.game) {
            Ok(running) => {
                running.window.request_redraw();
                self.running = Some(running);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                running.renderer.resize(size.width, size.height);
                running.window.request_redraw();
            }
            WindowEvent::Occluded(false) => running.window.request_redraw(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let key = match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => return event_loop.exit(),
                    PhysicalKey::Code(KeyCode::ArrowLeft) => Key::Left,
                    PhysicalKey::Code(KeyCode::ArrowRight) => Key::Right,
                    PhysicalKey::Code(KeyCode::ArrowUp) => Key::Up,
                    PhysicalKey::Code(KeyCode::ArrowDown) => Key::Down,
                    PhysicalKey::Code(KeyCode::Space) => Key::Space,
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => Key::Enter,
                    // Letters and digits go by what's printed on the key.
                    _ => match character(&event.key_without_modifiers()) {
                        Some(c) => Key::Character(c),
                        None => return,
                    },
                };
                match event.state {
                    ElementState::Pressed => {
                        running.held.insert(key);
                        if !event.repeat {
                            running.tapped.insert(key);
                        }
                    }
                    ElementState::Released => {
                        running.held.remove(&key);
                    }
                }
                running.window.request_redraw();
            }
            // Releases aren't reported to a window without focus.
            WindowEvent::Focused(false) => {
                running.held.clear();
            }
            WindowEvent::RedrawRequested => {
                // A new scene is shown after its first frame has run, so that
                // its camera is in place.
                if running.update(&self.game) {
                    running.window.request_redraw();
                    return;
                }
                match running.draw(&self.game) {
                    Ok(drawn) => {
                        self.retry_at =
                            (!drawn).then(|| Instant::now() + Duration::from_millis(100));
                        // Keep the frames coming if the scene has a frame event;
                        // otherwise there's nothing new to draw.
                        if drawn && running.stage.is_animated() {
                            running.window.request_redraw();
                        }
                    }
                    Err(error) => {
                        self.error = Some(error);
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.retry_at.is_some_and(|at| at <= Instant::now()) {
            self.retry_at = None;
            if let Some(running) = &self.running {
                running.window.request_redraw();
            }
        }
        event_loop.set_control_flow(match self.retry_at {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

/// Opens a window and plays `game` until the window is closed.
pub fn run(game: Game) -> Result<(), Box<dyn Error>> {
    match &game.author {
        Some(author) => println!("{} by {author}", game.name),
        None => println!("{}", game.name),
    }
    let mut app = App {
        game,
        running: None,
        retry_at: None,
        error: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Vec2 = Vec2::ONE;

    #[test]
    fn sweeping_stops_at_contact_without_tunneling() {
        let wall = Vec2::new(10.0, 0.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, wall, BOX, 0, 5.0), 5.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, wall, BOX, 0, 100.0), 8.0);
        assert_eq!(sweep(wall, BOX, Vec2::ZERO, BOX, 0, -100.0), -8.0);
    }

    #[test]
    fn sweeping_allows_sliding_and_leaving() {
        // Touching from above: free to move sideways and away, not down.
        let floor = Vec2::new(0.0, 2.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, floor, BOX, 0, 5.0), 5.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, floor, BOX, 1, -5.0), -5.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, floor, BOX, 1, 5.0), 0.0);
        // Boxes that start out overlapping don't get stuck.
        let inside = Vec2::new(1.0, 0.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, inside, BOX, 0, -5.0), -5.0);
        assert_eq!(sweep(Vec2::ZERO, BOX, inside, BOX, 0, 5.0), 5.0);
    }

    /// A walled room with three coins and a door that needs all of them. The
    /// first coin is straight below the player.
    const COIN_ROOM: &str = "game
name Coin Room
variables
    coins is 0
end
scene room
    object floor
        position at 0, 72
        collider 96, 8
    end
    object door
        position at 76, 52
        goal for player when coins is at least 3
            go to win
        end
        collider 8, 8
    end
    object coin 1
        position at 14, 54
        collectible by player
            change coins by 1
        end
        collider 4, 4
    end
    object coin 2
        position at 76, 14
        collectible by player
            change coins by 1
        end
        collider 4, 4
    end
    object coin 3
        position at 46, 50
        collectible by player
            change coins by 1
        end
        collider 4, 4
    end
    object player
        position at 14, 14
        collider 4, 4
    end
    on event frame
        when down key
            move player by 0, 1
        end
    end
end
scene win
end
start with room
end";

    fn example() -> (Game, Stage, Variables) {
        let game: Game = COIN_ROOM.parse().unwrap();
        let stage = Stage::new(&game, game.start);
        let variables = starting_values(&game);
        (game, stage, variables)
    }

    #[test]
    fn a_door_opens_once_every_coin_is_collected() {
        let (game, mut stage, mut variables) = example();
        // Puts the player where the named object is and runs a frame.
        let mut visit = |name: &str, variables: &mut Variables| {
            let objects = &game.scenes[0].objects;
            let index = |name| objects.iter().position(|o| o.name == name).unwrap();
            let to = objects[index(name)].position.into();
            *stage.position_mut(Target::Object(index("player"))) = to;
            stage.frame(&Keys::default(), 1.0 / 60.0, variables)
        };

        // The door does nothing without the coins.
        assert_eq!(visit("door", &mut variables), None);
        for (count, coin) in ["coin 1", "coin 2", "coin 3"].into_iter().enumerate() {
            assert_eq!(visit(coin, &mut variables), None);
            // Staying put doesn't collect it twice.
            assert_eq!(visit(coin, &mut variables), None);
            assert_eq!(variables, [count as f32 + 1.0]);
        }
        assert_eq!(visit("door", &mut variables), Some(1));
    }

    #[test]
    fn held_keys_walk_into_a_coin() {
        let (_, mut stage, mut variables) = example();
        let down = Keys {
            down: HashSet::from([Key::Down]),
            ..Keys::default()
        };
        for _ in 0..60 {
            stage.frame(&down, 1.0 / 60.0, &mut variables);
        }
        assert_eq!(variables, [1.0]);
    }

    #[test]
    fn goals_trigger_on_each_arrival() {
        let source = "game
name T
variables
    visits is 0
end
scene s
    object zone
        goal for dot
            change visits by 1
        end
        sprite
            x
        end
    end
    object dot
        position at 5, 0
        sprite
            x
        end
    end
end
start with s
end";
        let game: Game = source.parse().unwrap();
        let mut stage = Stage::new(&game, 0);
        let mut variables = starting_values(&game);
        for x in [0.0, 0.0, 5.0, 0.0] {
            stage.position_mut(Target::Object(1)).x = x;
            stage.frame(&Keys::default(), 0.0, &mut variables);
        }
        assert_eq!(variables, [2.0]);
    }

    #[test]
    fn text_shows_the_values_of_variables() {
        let pieces = [Piece::Literal("n = ".into()), Piece::Variable(0)];
        assert_eq!(fill_in(&pieces, &vec![2.0]), "n = 2");
        assert_eq!(fill_in(&pieces, &vec![-0.0]), "n = 0");
        assert_eq!(fill_in(&pieces, &vec![1.5]), "n = 1.50");
    }

    #[test]
    fn events_happen_when_they_should() {
        let source = "game
name T
variables
    starts is 0
    ticks is 0
    presses is 0
    held is 0
    late is 0
end
scene s
    on event start
        change starts by 1
    end
    on event every 1 second
        change ticks by 1
    end
    on event frame
        when space key pressed
            change presses by 1
        end
        when space key
            change held by 1
        end
        when ticks is at least 2
            change late by 1
        end
    end
end
start with s
end";
        let game: Game = source.parse().unwrap();
        let mut stage = Stage::new(&game, 0);
        let mut variables = starting_values(&game);
        let space = HashSet::from([Key::Space]);
        let first = Keys {
            down: space.clone(),
            pressed: space.clone(),
        };
        let still = Keys {
            down: space,
            ..Keys::default()
        };
        stage.frame(&first, 0.5, &mut variables);
        for _ in 0..4 {
            stage.frame(&still, 0.5, &mut variables);
        }
        // 2.5 seconds: the condition held for the last frame only, as the
        // second tick came after that frame's `when` blocks on the fourth.
        assert_eq!(variables, [1.0, 2.0, 1.0, 5.0, 1.0]);
    }
}
