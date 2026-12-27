//! The game description language.
//!
//! ```text
//! game
//!     name Demo Game
//!     author Someone
//!
//!     colors
//!         background is 000000
//!         1 is D53642
//!     end
//!
//!     scene Main Menu
//!         object Player
//!             position at 0, 0
//!             collider
//!             sprite
//!                 1  1
//!                 1111
//!             end
//!         end
//!
//!         on event start
//!             set coins to 0
//!         end
//!
//!         on event every 2 seconds
//!             change time by 2
//!         end
//!
//!         on event frame
//!             when left key
//!                 move Player by -1, 0
//!             end
//!             move camera to Player's x, Player's y
//!         end
//!     end
//!
//!     start with Main Menu
//! end
//! ```
//!
//! Games can also have global `variables`, objects that show `text`, and
//! objects that react to being touched:
//!
//! ```text
//! variables
//!     coins is 0
//! end
//!
//! object coin
//!     collectible by Player
//!         change coins by 1
//!     end
//!     ...
//! end
//!
//! object exit
//!     goal for Player when coins is at least 3
//!         go to Win
//!     end
//!     ...
//! end
//!
//! object counter
//!     text Coins: {coins}
//!     font 8px
//!     pinned
//! end
//! ```
//!
//! Each statement goes on its own line. Indentation is only significant inside
//! `sprite`, where each character is a pixel in the color of that name and a
//! space is a transparent one. `x` is white unless `colors` says otherwise.
//!
//! In place of a `sprite`, an object can have a `tilemap`: a grid of small
//! sprites, arranged by a `map` with one character per tile.
//!
//! ```text
//! tilemap
//!     tiles
//!         w is
//!             33
//!             33
//!         end
//!     end
//!     map
//!         www
//!         w w
//!     end
//! end
//! ```

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::iter::Enumerate;
use std::str::{FromStr, Lines};

pub use crate::renderer::FontSize;

/// The largest sprite width or height, small enough for any GPU.
const MAX_SPRITE_SIZE: usize = 2048;
/// The largest tilemap width or height.
const MAX_MAP_SIZE: usize = 512;

#[derive(Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub author: Option<String>,
    /// As `0xRRGGBB`, like all colors here.
    pub background: Option<u32>,
    /// Has every character used by a sprite.
    pub colors: HashMap<char, u32>,
    /// Global variables, with the values they start at.
    pub variables: Vec<Variable>,
    pub scenes: Vec<Scene>,
    /// Index into `scenes` of the one to start with.
    pub start: usize,
}

#[derive(Debug, PartialEq)]
pub struct Variable {
    pub name: String,
    pub value: f32,
}

#[derive(Debug, PartialEq)]
pub struct Scene {
    pub name: String,
    /// In the order they're drawn: later objects cover earlier ones.
    pub objects: Vec<Object>,
    /// Run once, before the first frame, set up by `on event start`.
    pub on_start: Vec<Action>,
    pub timers: Vec<Timer>,
    /// The `when` blocks of `on event frame`, run before `every_frame`.
    pub bindings: Vec<Binding>,
    /// The rest of `on event frame`, run in order every frame.
    pub every_frame: Vec<Action>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub when: When,
    /// Run in order on each frame that `when` is true.
    pub actions: Vec<Action>,
}

/// `on event every <seconds> seconds`.
#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    pub seconds: f32,
    pub actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// Every frame the key is down.
    Held(Key),
    /// Once each time the key goes down.
    Pressed(Key),
    /// Every frame the condition is met.
    Is(Condition),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    /// A lowercase letter or a digit.
    Character(char),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Move {
        target: Target,
        mode: Mode,
        x: Value,
        y: Value,
    },
    /// Sets the variable at this index of [`Game::variables`].
    Set { variable: usize, value: Value },
    /// Adds to a variable.
    Change { variable: usize, by: Value },
    /// Starts the scene at this index of [`Game::scenes`] afresh.
    GoTo(usize),
}

/// Something with a position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Camera,
    /// Index into the scene's `objects`.
    Object(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Move to a position.
    To,
    /// Move by an amount, in sprite pixels per 60th of a second.
    By,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f32),
    /// The current position of something, as in `player's x`.
    Property(Target, Axis),
    /// The variable at this index of [`Game::variables`].
    Variable(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Debug, PartialEq)]
pub struct Object {
    pub name: String,
    /// Where the top left of the object is, in sprite pixels, with +x to the right and +y down.
    pub position: (f32, f32),
    pub sprite: Option<Sprite>,
    pub tilemap: Option<Tilemap>,
    pub collider: Option<Collider>,
    pub text: Option<Text>,
    /// Placed relative to the top left of the window, ignoring the camera.
    pub pinned: bool,
    /// What happens when another object touches this one.
    pub touch: Option<Touch>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: Vec<Piece>,
    pub size: FontSize,
    /// A key of [`Game::colors`].
    pub color: char,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Literal(String),
    /// Stands for the value of the variable at this index.
    Variable(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    pub kind: TouchKind,
    /// Index into the scene's `objects` of the one that does the touching.
    pub by: usize,
    pub condition: Option<Condition>,
    pub actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchKind {
    /// Disappears, the first time.
    Collectible,
    /// Stays, and triggers again after being left and returned to.
    Goal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Condition {
    pub variable: usize,
    pub comparison: Comparison,
    pub value: Value,
}

/// How a variable has to compare with a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comparison {
    Equal,
    AtLeast,
    AtMost,
}

/// What's solid about an object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Collider {
    /// A box with its top left at the object's position, in sprite pixels.
    Box { width: f32, height: f32 },
    /// Every tile placed by the object's tilemap.
    Tiles,
}

/// A grid of tiles, with its top left at its object's position.
#[derive(Debug, PartialEq)]
pub struct Tilemap {
    /// All the same size.
    pub tiles: Vec<Sprite>,
    /// In tiles, like `height`.
    pub width: usize,
    pub height: usize,
    /// Row-major, `width * height` long. Each is an index into `tiles`, or
    /// `None` if empty.
    pub cells: Vec<Option<usize>>,
}

#[derive(Debug, PartialEq)]
pub struct Sprite {
    pub width: usize,
    pub height: usize,
    /// Row-major, `width * height` long. Each is a key of [`Game::colors`], or
    /// `None` if transparent.
    pub pixels: Vec<Option<char>>,
}

impl Sprite {
    /// Adds transparent pixels to the right and bottom, up to the given size.
    fn pad(&mut self, width: usize, height: usize) {
        self.pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let inside = x < self.width && y < self.height;
                inside.then(|| self.pixels[y * self.width + x]).flatten()
            })
            .collect();
        (self.width, self.height) = (width, height);
    }
}

/// Why a game file couldn't be parsed.
#[derive(Debug, PartialEq)]
pub struct ParseError {
    /// Counting from 1.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl Error for ParseError {}

impl FromStr for Game {
    type Err = ParseError;

    fn from_str(source: &str) -> Result<Self, ParseError> {
        // Some editors put a byte order mark at the start of a file.
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        Parser {
            lines: source.lines().enumerate(),
            line: 0,
            used_colors: Vec::new(),
        }
        .game()
    }
}

/// An action as written. What it names may not have been defined yet.
struct Written<'a> {
    kind: Kind<'a>,
    line: usize,
}

enum Kind<'a> {
    Move {
        target: &'a str,
        mode: Mode,
        x: Operand<'a>,
        y: Operand<'a>,
    },
    Set(&'a str, Operand<'a>),
    Change(&'a str, Operand<'a>),
    GoTo(&'a str),
}

/// A scene whose names haven't been looked up yet.
struct Draft<'a> {
    name: &'a str,
    objects: Vec<Object>,
    /// Indices of objects, with what still has to be resolved for them.
    texts: Vec<(usize, &'a str, usize)>,
    touches: Vec<(usize, WrittenTouch<'a>)>,
    start: Vec<Written<'a>>,
    timers: Vec<(f32, Vec<Written<'a>>)>,
    events: Vec<(WrittenWhen<'a>, Vec<Written<'a>>)>,
    frame: Vec<Written<'a>>,
}

/// A [`Condition`] as written.
#[derive(Clone, Copy)]
struct WrittenCondition<'a> {
    variable: &'a str,
    comparison: Comparison,
    value: Operand<'a>,
}

enum WrittenWhen<'a> {
    Held(Key),
    Pressed(Key),
    Is(WrittenCondition<'a>, usize),
}

struct WrittenTouch<'a> {
    kind: TouchKind,
    by: &'a str,
    condition: Option<WrittenCondition<'a>>,
    actions: Vec<Written<'a>>,
    line: usize,
}

/// The names that can be referred to from a scene.
struct Names<'b> {
    scene: String,
    objects: &'b [Object],
    variables: &'b [Variable],
    scenes: &'b [&'b str],
}

/// A [`Value`] as written.
#[derive(Clone, Copy)]
enum Operand<'a> {
    Number(f32),
    Property(&'a str, Axis),
    Variable(&'a str),
}

struct Parser<'a> {
    lines: Enumerate<Lines<'a>>,
    /// The number of the line read last.
    line: usize,
    /// Each color a sprite uses and where it's first used. Checked at the
    /// end, as `colors` may come after the scenes.
    used_colors: Vec<(char, usize)>,
}

impl<'a> Parser<'a> {
    fn error<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError {
            line: self.line,
            message: message.into(),
        })
    }

    fn next_line(&mut self) -> Option<&'a str> {
        let (index, line) = self.lines.next()?;
        self.line = index + 1;
        Some(line)
    }

    /// The next line that isn't blank, split into its first word and the rest.
    fn statement(&mut self) -> Option<(&'a str, &'a str)> {
        loop {
            let line = self.next_line()?.trim();
            if !line.is_empty() {
                let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                return Some((word, rest.trim_start()));
            }
        }
    }

    /// Like `statement`, for use inside a block that still needs its `end`.
    fn statement_in(&mut self, block: &str) -> Result<(&'a str, &'a str), ParseError> {
        match self.statement() {
            Some(statement) => Ok(statement),
            None => self.error(format!("the file ended before the `end` of {block}")),
        }
    }

    fn game(&mut self) -> Result<Game, ParseError> {
        if self.statement() != Some(("game", "")) {
            return self.error("a game file must begin with `game`");
        }

        let mut name = None;
        let mut author = None;
        let mut drafts: Vec<Draft> = Vec::new();
        let mut variables = None;
        let mut background = None;
        let mut colors = None;
        // The scene may be defined later, so resolve it at the end.
        let mut start = None;
        loop {
            match self.statement_in("`game`")? {
                ("end", "") => break,
                ("name", value) => self.set(&mut name, "name", value)?,
                ("author", value) => self.set(&mut author, "author", value)?,
                ("colors", "") => {
                    if colors.is_some() {
                        return self.error("`colors` is given twice");
                    }
                    colors = Some(self.colors(&mut background)?);
                }
                ("variables", "") => {
                    if variables.is_some() {
                        return self.error("`variables` is given twice");
                    }
                    variables = Some(self.variables()?);
                }
                ("scene", value) => {
                    // Duplicates would make `start with` ambiguous.
                    if drafts.iter().any(|scene| scene.name == value) {
                        return self.error(format!("there is already a scene named `{value}`"));
                    }
                    drafts.push(self.scene(value)?);
                }
                ("start", value) => {
                    let Some(scene) = value.strip_prefix("with ") else {
                        return self.error("expected `start with <scene name>`");
                    };
                    if start.is_some() {
                        return self.error("`start with` is given twice");
                    }
                    start = Some((scene.trim(), self.line));
                }
                (word, _) => return self.error(format!("unexpected `{word}` in `game`")),
            }
        }
        if self.statement().is_some() {
            return self.error("nothing may follow the `end` of `game`");
        }

        let Some(name) = name else {
            return self.error("the game has no `name`");
        };
        let Some((start, start_line)) = start else {
            return self.error("the game has no `start with <scene name>`");
        };
        let scene_names: Vec<&str> = drafts.iter().map(|scene| scene.name).collect();
        let Some(start) = scene_names.iter().position(|&scene| scene == start) else {
            self.line = start_line;
            return self.error(format!("there is no scene named `{start}`"));
        };
        let variables = variables.unwrap_or_default();
        let scenes = drafts
            .into_iter()
            .map(|draft| self.finish(draft, &variables, &scene_names))
            .collect::<Result<_, _>>()?;
        let mut colors = colors.unwrap_or_default();
        colors.entry('x').or_insert(0xffffff);
        for &(color, line) in &self.used_colors {
            if !colors.contains_key(&color) {
                self.line = line;
                return self.error(format!("there is no color named `{color}`"));
            }
        }

        Ok(Game {
            name,
            author,
            background,
            colors,
            variables,
            scenes,
            start,
        })
    }

    /// Parses the body of `colors`.
    fn colors(&mut self, background: &mut Option<u32>) -> Result<HashMap<char, u32>, ParseError> {
        let mut colors = HashMap::new();
        loop {
            let (name, value) = self.statement_in("`colors`")?;
            if (name, value) == ("end", "") {
                return Ok(colors);
            }
            let hex = value
                .strip_prefix("is ")
                .map(str::trim)
                .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok());
            let Some(hex) = hex else {
                return self.error(format!("expected `{name} is RRGGBB`"));
            };
            let mut characters = name.chars();
            let repeated = match (characters.next(), characters.next()) {
                _ if name == "background" => background.replace(hex).is_some(),
                (Some(character), None) => colors.insert(character, hex).is_some(),
                _ => {
                    return self.error(format!(
                        "a color's name must be `background` or one character, not `{name}`"
                    ));
                }
            };
            if repeated {
                return self.error(format!("the color `{name}` is given twice"));
            }
        }
    }

    /// Stores a property that takes text and may only be given once.
    fn set(&self, slot: &mut Option<String>, key: &str, value: &str) -> Result<(), ParseError> {
        if value.is_empty() {
            return self.error(format!("`{key}` needs a value"));
        }
        if slot.replace(value.to_owned()).is_some() {
            return self.error(format!("`{key}` is given twice"));
        }
        Ok(())
    }

    /// Parses the body of `variables`.
    fn variables(&mut self) -> Result<Vec<Variable>, ParseError> {
        let mut variables: Vec<Variable> = Vec::new();
        loop {
            let (word, rest) = self.statement_in("`variables`")?;
            if (word, rest) == ("end", "") {
                return Ok(variables);
            }
            let line = format!("{word} {rest}");
            let parsed = line
                .rsplit_once(" is ")
                .and_then(|(name, value)| Some((name.trim(), number(value.trim())?)));
            let Some((name, value)) = parsed else {
                return self.error("expected `<name> is <number>`");
            };
            // These would read as something else.
            if number(name).is_some() || name.contains("'s ") || name.contains(['{', '}']) {
                return self.error(format!("`{name}` can't be a variable's name"));
            }
            if variables.iter().any(|variable| variable.name == name) {
                return self.error(format!("the variable `{name}` is given twice"));
            }
            variables.push(Variable {
                name: name.to_owned(),
                value,
            });
        }
    }

    fn scene(&mut self, name: &'a str) -> Result<Draft<'a>, ParseError> {
        if name.is_empty() {
            return self.error("`scene` needs a name");
        }
        let block = format!("scene `{name}`");
        let mut objects: Vec<Object> = Vec::new();
        let mut texts = Vec::new();
        let mut touches = Vec::new();
        let mut start = Vec::new();
        let mut timers = Vec::new();
        let mut events = Vec::new();
        let mut frame = Vec::new();
        loop {
            match self.statement_in(&block)? {
                ("end", "") => break,
                ("object", value) => {
                    // Actions refer to objects by name.
                    if value == "camera" {
                        return self.error("`camera` is taken, so no object can be named that");
                    }
                    if objects.iter().any(|object| object.name == value) {
                        return self.error(format!("{block} already has an object `{value}`"));
                    }
                    let (object, text, touch) = self.object(value)?;
                    let index = objects.len();
                    texts.extend(text.map(|(content, line)| (index, content, line)));
                    touches.extend(touch.map(|touch| (index, touch)));
                    objects.push(object);
                }
                ("on", "event frame") => self.event_frame(&mut events, &mut frame)?,
                ("on", "event start") => start.extend(self.actions("`on event start`")?),
                ("on", value) => {
                    let Some(period) = value.strip_prefix("event every ") else {
                        return self.error(format!(
                            "expected `on event start`, `frame` or `every <n> seconds`, \
                             not `on {value}`"
                        ));
                    };
                    let seconds = self.period(period)?;
                    timers.push((seconds, self.actions("`on event every`")?));
                }
                ("event", _) => return self.error("events are written `on event ...`"),
                (word, _) => return self.error(format!("unexpected `{word}` in {block}")),
            }
        }

        Ok(Draft {
            name,
            objects,
            texts,
            touches,
            start,
            timers,
            events,
            frame,
        })
    }

    /// Looks up everything a scene refers to by name.
    fn finish(
        &mut self,
        draft: Draft,
        variables: &[Variable],
        scenes: &[&str],
    ) -> Result<Scene, ParseError> {
        let mut objects = draft.objects;
        let names = Names {
            scene: format!("scene `{}`", draft.name),
            objects: &objects,
            variables,
            scenes,
        };

        let mut texts = Vec::new();
        for (index, content, line) in draft.texts {
            self.line = line;
            texts.push((index, self.pieces(content, &names)?));
        }

        let mut touches = Vec::new();
        for (index, written) in draft.touches {
            self.line = written.line;
            let by = self.object_named(written.by, &names)?;
            if by == index {
                return self.error("an object can't touch itself");
            }
            for object in [&objects[index], &objects[by]] {
                if size(object).is_none() {
                    return self.error(format!(
                        "`{}` needs a sprite, tilemap or collider to be touched",
                        object.name
                    ));
                }
                if object.pinned {
                    return self.error("pinned objects can't be touched");
                }
            }
            let condition = match written.condition {
                None => None,
                Some(condition) => Some(self.resolve_condition(condition, &names)?),
            };
            let touch = Touch {
                kind: written.kind,
                by,
                condition,
                actions: self.resolve(written.actions, &names)?,
            };
            touches.push((index, touch));
        }

        let mut bindings = Vec::new();
        for (when, written) in draft.events {
            let when = match when {
                WrittenWhen::Held(key) => When::Held(key),
                WrittenWhen::Pressed(key) => When::Pressed(key),
                WrittenWhen::Is(condition, line) => {
                    self.line = line;
                    When::Is(self.resolve_condition(condition, &names)?)
                }
            };
            let actions = self.resolve(written, &names)?;
            bindings.push(Binding { when, actions });
        }
        let on_start = self.resolve(draft.start, &names)?;
        let mut timers = Vec::new();
        for (seconds, written) in draft.timers {
            let actions = self.resolve(written, &names)?;
            timers.push(Timer { seconds, actions });
        }
        let every_frame = self.resolve(draft.frame, &names)?;

        for (index, content) in texts {
            if let Some(text) = &mut objects[index].text {
                text.content = content;
            }
        }
        for (index, touch) in touches {
            objects[index].touch = Some(touch);
        }
        Ok(Scene {
            name: draft.name.to_owned(),
            objects,
            on_start,
            timers,
            bindings,
            every_frame,
        })
    }

    fn resolve_condition(
        &self,
        written: WrittenCondition,
        names: &Names,
    ) -> Result<Condition, ParseError> {
        Ok(Condition {
            variable: self.variable_named(written.variable, names)?,
            comparison: written.comparison,
            value: self.value(written.value, names)?,
        })
    }

    /// Splits text at each `{variable}`.
    fn pieces(&self, mut text: &str, names: &Names) -> Result<Vec<Piece>, ParseError> {
        let mut pieces = Vec::new();
        while let Some((before, after)) = text.split_once('{') {
            let Some((name, rest)) = after.split_once('}') else {
                return self.error("a `{` in text needs a matching `}`");
            };
            if !before.is_empty() {
                pieces.push(Piece::Literal(before.to_owned()));
            }
            pieces.push(Piece::Variable(self.variable_named(name, names)?));
            text = rest;
        }
        if !text.is_empty() {
            pieces.push(Piece::Literal(text.to_owned()));
        }
        Ok(pieces)
    }

    fn object_named(&self, name: &str, names: &Names) -> Result<usize, ParseError> {
        match names.objects.iter().position(|object| object.name == name) {
            Some(index) => Ok(index),
            None => self.error(format!("{} has no object `{name}`", names.scene)),
        }
    }

    fn variable_named(&self, name: &str, names: &Names) -> Result<usize, ParseError> {
        match names.variables.iter().position(|v| v.name == name) {
            Some(index) => Ok(index),
            None => self.error(format!("there is no variable named `{name}`")),
        }
    }

    fn target(&self, name: &str, names: &Names) -> Result<Target, ParseError> {
        match name {
            "camera" => Ok(Target::Camera),
            _ => Ok(Target::Object(self.object_named(name, names)?)),
        }
    }

    fn value(&self, operand: Operand, names: &Names) -> Result<Value, ParseError> {
        Ok(match operand {
            Operand::Number(number) => Value::Number(number),
            Operand::Property(name, axis) => Value::Property(self.target(name, names)?, axis),
            Operand::Variable(name) => Value::Variable(self.variable_named(name, names)?),
        })
    }

    /// Replaces the names in actions with what they refer to.
    fn resolve(&mut self, written: Vec<Written>, names: &Names) -> Result<Vec<Action>, ParseError> {
        let mut actions = Vec::new();
        for Written { kind, line } in written {
            // Report mistakes where the action is.
            self.line = line;
            actions.push(match kind {
                Kind::Move { target, mode, x, y } => Action::Move {
                    target: self.target(target, names)?,
                    mode,
                    x: self.value(x, names)?,
                    y: self.value(y, names)?,
                },
                Kind::Set(variable, value) => Action::Set {
                    variable: self.variable_named(variable, names)?,
                    value: self.value(value, names)?,
                },
                Kind::Change(variable, by) => Action::Change {
                    variable: self.variable_named(variable, names)?,
                    by: self.value(by, names)?,
                },
                Kind::GoTo(scene) => match names.scenes.iter().position(|&s| s == scene) {
                    Some(index) => Action::GoTo(index),
                    None => return self.error(format!("there is no scene named `{scene}`")),
                },
            });
        }
        Ok(actions)
    }

    /// Parses the body of an `on event frame`.
    fn event_frame(
        &mut self,
        events: &mut Vec<(WrittenWhen<'a>, Vec<Written<'a>>)>,
        frame: &mut Vec<Written<'a>>,
    ) -> Result<(), ParseError> {
        loop {
            match self.statement_in("`on event frame`")? {
                ("end", "") => return Ok(()),
                ("when", value) => {
                    let when = self.when(value)?;
                    events.push((when, self.actions("`when`")?));
                }
                (word, value) => frame.push(self.action(word, value, "`on event frame`")?),
            }
        }
    }

    /// Parses what follows `when` in `on event frame`.
    fn when(&self, value: &'a str) -> Result<WrittenWhen<'a>, ParseError> {
        if let Some(key) = value.strip_suffix(" key pressed") {
            Ok(WrittenWhen::Pressed(self.key(key)?))
        } else if let Some(key) = value.strip_suffix(" key") {
            Ok(WrittenWhen::Held(self.key(key)?))
        } else if value.contains(" is ") {
            Ok(WrittenWhen::Is(self.condition(value)?, self.line))
        } else {
            self.error("expected `when <key> key`, `<key> key pressed` or `<variable> is <value>`")
        }
    }

    fn key(&self, name: &str) -> Result<Key, ParseError> {
        let mut characters = name.chars();
        Ok(match name.trim() {
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "space" => Key::Space,
            "enter" => Key::Enter,
            _ => match (characters.next(), characters.next()) {
                (Some(c @ ('a'..='z' | '0'..='9')), None) => Key::Character(c),
                _ => {
                    return self.error(format!(
                        "there is no `{name}` key: use an arrow, `space`, `enter`, \
                         a lowercase letter or a digit"
                    ));
                }
            },
        })
    }

    /// Parses the `<n> seconds` of a timer.
    fn period(&self, text: &str) -> Result<f32, ParseError> {
        let seconds = text
            .strip_suffix(" seconds")
            .or_else(|| text.strip_suffix(" second"))
            .and_then(|seconds| number(seconds.trim()))
            // Much shorter than a frame would never catch up.
            .filter(|&seconds| seconds >= 0.01);
        match seconds {
            Some(seconds) => Ok(seconds),
            None => self.error("expected `on event every <n> seconds`, with n at least 0.01"),
        }
    }

    /// Parses actions up to the `end` of `block`.
    fn actions(&mut self, block: &str) -> Result<Vec<Written<'a>>, ParseError> {
        let mut actions = Vec::new();
        loop {
            match self.statement_in(block)? {
                ("end", "") => return Ok(actions),
                (word, value) => actions.push(self.action(word, value, block)?),
            }
        }
    }

    /// Parses one action, which starts with `word`.
    fn action(&self, word: &str, value: &'a str, block: &str) -> Result<Written<'a>, ParseError> {
        // Split at the last separator, as names can contain spaces.
        let split = |separator| {
            let (name, operand) = value.rsplit_once(separator)?;
            Some((name.trim(), operand.trim()))
        };
        let kind = match word {
            "move" => self.movement(value)?,
            "set" => match split(" to ") {
                Some((name, operand)) => Kind::Set(name, self.operand(operand)?),
                None => return self.error("expected `set <variable> to <value>`"),
            },
            "change" => match split(" by ") {
                Some((name, operand)) => Kind::Change(name, self.operand(operand)?),
                None => return self.error("expected `change <variable> by <value>`"),
            },
            "go" => match value.strip_prefix("to ") {
                Some(scene) => Kind::GoTo(scene.trim()),
                None => return self.error("expected `go to <scene>`"),
            },
            _ => return self.error(format!("unexpected `{word}` in {block}")),
        };
        Ok(Written {
            kind,
            line: self.line,
        })
    }

    /// Parses what follows `move`.
    fn movement(&self, value: &'a str) -> Result<Kind<'a>, ParseError> {
        const EXPECTED: &str =
            "expected `move <object> by <x>, <y>` or `move <object> to <x>, <y>`";
        // Split at the last `by` or `to`, as names can contain spaces.
        let split = [(" by ", Mode::By), (" to ", Mode::To)]
            .into_iter()
            .filter_map(|(word, mode)| Some((value.rfind(word)?, word, mode)))
            .max_by_key(|&(at, ..)| at);
        let Some((at, word, mode)) = split else {
            return self.error(EXPECTED);
        };
        let Some((x, y)) = value[at + word.len()..].split_once(',') else {
            return self.error(EXPECTED);
        };
        Ok(Kind::Move {
            target: value[..at].trim(),
            mode,
            x: self.operand(x.trim())?,
            y: self.operand(y.trim())?,
        })
    }

    /// Parses a number, a property such as `player's x` or a variable.
    fn operand(&self, text: &'a str) -> Result<Operand<'a>, ParseError> {
        if let Some(number) = number(text) {
            return Ok(Operand::Number(number));
        }
        for (suffix, axis) in [("'s x", Axis::X), ("'s y", Axis::Y)] {
            if let Some(name) = text.strip_suffix(suffix) {
                return Ok(Operand::Property(name, axis));
            }
        }
        if text.is_empty() {
            return self.error("a value is missing");
        }
        Ok(Operand::Variable(text))
    }

    /// Parses what follows `collectible` or `goal`, and its actions.
    fn touch(&mut self, kind: TouchKind, value: &'a str) -> Result<WrittenTouch<'a>, ParseError> {
        let (word, expected) = match kind {
            TouchKind::Collectible => ("by ", "expected `collectible by <object>`"),
            TouchKind::Goal => ("for ", "expected `goal for <object>`"),
        };
        let line = self.line;
        let Some(rest) = value.strip_prefix(word) else {
            return self.error(expected);
        };
        let (by, condition) = match rest.split_once(" when ") {
            Some((by, condition)) => (by, Some(self.condition(condition)?)),
            None => (rest, None),
        };
        let block = match kind {
            TouchKind::Collectible => "`collectible`",
            TouchKind::Goal => "`goal`",
        };
        Ok(WrittenTouch {
            kind,
            by: by.trim(),
            condition,
            actions: self.actions(block)?,
            line,
        })
    }

    /// Parses `<variable> is <value>`, `is at least <value>` or
    /// `is at most <value>`.
    fn condition(&self, text: &'a str) -> Result<WrittenCondition<'a>, ParseError> {
        let Some((name, value)) = text.split_once(" is ") else {
            return self.error("expected `when <variable> is <value>`");
        };
        let value = value.trim();
        let (comparison, value) = if let Some(value) = value.strip_prefix("at least ") {
            (Comparison::AtLeast, value)
        } else if let Some(value) = value.strip_prefix("at most ") {
            (Comparison::AtMost, value)
        } else {
            (Comparison::Equal, value)
        };
        Ok(WrittenCondition {
            variable: name.trim(),
            comparison,
            value: self.operand(value.trim())?,
        })
    }

    /// Parses an object, along with its text and touch block, which are
    /// resolved later.
    #[allow(clippy::type_complexity)]
    fn object(
        &mut self,
        name: &str,
    ) -> Result<(Object, Option<(&'a str, usize)>, Option<WrittenTouch<'a>>), ParseError> {
        if name.is_empty() {
            return self.error("`object` needs a name");
        }
        let block = format!("object `{name}`");
        let mut position = None;
        let mut sprite = None;
        let mut tilemap = None;
        // `Some(None)` is a collider that takes its size from the sprite.
        let mut collider = None;
        let mut text = None;
        let mut font = None;
        let mut color = None;
        let mut pinned = false;
        let mut touch = None;
        loop {
            match self.statement_in(&block)? {
                ("end", "") => break,
                ("position", value) => {
                    if position.replace(self.position(value)?).is_some() {
                        return self.error("`position` is given twice");
                    }
                }
                ("sprite", "") => {
                    if sprite.replace(self.sprite()?).is_some() {
                        return self.error("`sprite` is given twice");
                    }
                }
                ("tilemap", "") => {
                    if tilemap.replace(self.tilemap()?).is_some() {
                        return self.error("`tilemap` is given twice");
                    }
                }
                ("text", value) => {
                    if value.is_empty() {
                        return self.error("`text` needs something to show");
                    }
                    if text.replace((value, self.line)).is_some() {
                        return self.error("`text` is given twice");
                    }
                }
                ("font", value) => {
                    let size = match value {
                        "4px" => FontSize::Px4,
                        "8px" => FontSize::Px8,
                        "16px" => FontSize::Px16,
                        _ => return self.error("the font sizes are `4px`, `8px` and `16px`"),
                    };
                    if font.replace(size).is_some() {
                        return self.error("`font` is given twice");
                    }
                }
                ("color", value) => {
                    let mut characters = value.chars();
                    let (Some(name), None) = (characters.next(), characters.next()) else {
                        return self.error("expected `color <name>`, a single character");
                    };
                    if color.replace(name).is_some() {
                        return self.error("`color` is given twice");
                    }
                    self.used_colors.push((name, self.line));
                }
                ("pinned", "") => pinned = true,
                ("collectible", value) => {
                    let written = self.touch(TouchKind::Collectible, value)?;
                    if touch.replace(written).is_some() {
                        return self.error("an object can have one `collectible` or `goal`");
                    }
                }
                ("goal", value) => {
                    let written = self.touch(TouchKind::Goal, value)?;
                    if touch.replace(written).is_some() {
                        return self.error("an object can have one `collectible` or `goal`");
                    }
                }
                ("collider", value) => {
                    let size = match value {
                        "" => None,
                        _ => Some(self.size(value)?),
                    };
                    if collider.replace((size, self.line)).is_some() {
                        return self.error("`collider` is given twice");
                    }
                }
                (word, _) => return self.error(format!("unexpected `{word}` in {block}")),
            }
        }
        let looks = [sprite.is_some(), tilemap.is_some(), text.is_some()];
        if looks.into_iter().filter(|&has| has).count() > 1 {
            return self.error(format!(
                "{block} can only have one of `sprite`, `tilemap` and `text`"
            ));
        }
        if text.is_none() && (font.is_some() || color.is_some()) {
            return self.error(format!("{block} needs `text` to use `font` or `color`"));
        }
        // Only now is it certain what a bare `collider` covers.
        let collider = match collider {
            None => None,
            Some((Some((width, height)), _)) => Some(Collider::Box { width, height }),
            Some((None, line)) => match (&sprite, &tilemap) {
                (Some(sprite), _) => Some(Collider::Box {
                    width: sprite.width as f32,
                    height: sprite.height as f32,
                }),
                (None, Some(_)) => Some(Collider::Tiles),
                (None, None) => {
                    self.line = line;
                    return self.error(format!(
                        "{block} has no sprite, so use `collider <width>, <height>`"
                    ));
                }
            },
        };
        if pinned && collider.is_some() {
            return self.error(format!("{block} is pinned, so it can't have a `collider`"));
        }
        let object = Object {
            name: name.to_owned(),
            position: position.unwrap_or_default(),
            sprite,
            tilemap,
            collider,
            text: text.map(|_| Text {
                content: Vec::new(),
                size: font.unwrap_or_default(),
                color: color.unwrap_or('x'),
            }),
            pinned,
            touch: None,
        };
        Ok((object, text, touch))
    }

    /// Parses the body of a `tilemap`.
    fn tilemap(&mut self) -> Result<Tilemap, ParseError> {
        let mut tiles = None;
        let mut map = None;
        loop {
            match self.statement_in("`tilemap`")? {
                ("end", "") => break,
                ("tiles", "") => {
                    if tiles.replace(self.tiles()?).is_some() {
                        return self.error("`tiles` is given twice");
                    }
                }
                ("map", "") => {
                    if map.replace(self.rows("map")?).is_some() {
                        return self.error("`map` is given twice");
                    }
                }
                (word, _) => return self.error(format!("unexpected `{word}` in `tilemap`")),
            }
        }
        let Some((names, tiles)) = tiles else {
            return self.error("the tilemap has no `tiles`");
        };
        let Some((first_line, rows)) = map else {
            return self.error("the tilemap has no `map`");
        };

        let width = rows
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0);
        let height = rows.len();
        if width == 0 {
            return self.error("the map is empty");
        }
        if width > MAX_MAP_SIZE || height > MAX_MAP_SIZE {
            return self.error(format!(
                "a map can be at most {MAX_MAP_SIZE} tiles wide and tall"
            ));
        }
        let mut cells = Vec::with_capacity(width * height);
        for (i, row) in rows.iter().enumerate() {
            let padded = row.chars().chain(std::iter::repeat(' '));
            for character in padded.take(width) {
                let tile = names.iter().position(|&name| name == character);
                if tile.is_none() && character != ' ' {
                    self.line = first_line + i;
                    return self.error(if character.is_whitespace() {
                        "indent map rows alike, and use spaces for empty tiles".to_owned()
                    } else {
                        format!("there is no tile named `{character}`")
                    });
                }
                cells.push(tile);
            }
        }

        Ok(Tilemap {
            tiles,
            width,
            height,
            cells,
        })
    }

    /// Parses the body of `tiles`, returning each one's name and sprite.
    fn tiles(&mut self) -> Result<(Vec<char>, Vec<Sprite>), ParseError> {
        let mut names = Vec::new();
        let mut tiles: Vec<Sprite> = Vec::new();
        loop {
            let (name, value) = self.statement_in("`tiles`")?;
            if (name, value) == ("end", "") {
                // Empty space at the end of a row or tile is easy to lose in a
                // text file, so pad them all to the same size.
                let width = tiles.iter().map(|tile| tile.width).max().unwrap_or(0);
                let height = tiles.iter().map(|tile| tile.height).max().unwrap_or(0);
                for tile in &mut tiles {
                    tile.pad(width, height);
                }
                return Ok((names, tiles));
            }
            let mut characters = name.chars();
            let (Some(character), None, "is") = (characters.next(), characters.next(), value)
            else {
                return self.error("expected `<character> is`, followed by the tile's pixels");
            };
            if names.contains(&character) {
                return self.error(format!("the tile `{character}` is given twice"));
            }
            names.push(character);
            tiles.push(self.sprite()?);
        }
    }

    /// Parses the `<width>, <height>` of a collider.
    fn size(&self, value: &str) -> Result<(f32, f32), ParseError> {
        match pair(value).filter(|&(width, height)| width > 0.0 && height > 0.0) {
            Some(size) => Ok(size),
            None => self.error("expected `collider` or `collider <width>, <height>`"),
        }
    }

    /// Parses the `at <x>, <y>` of a position.
    fn position(&self, value: &str) -> Result<(f32, f32), ParseError> {
        match value.strip_prefix("at ").and_then(pair) {
            Some(position) => Ok(position),
            None => self.error("expected `position at <x>, <y>`"),
        }
    }

    /// Reads the rows of a picture up to `end`, returning the line number of
    /// the first and the rows without the file's indentation.
    fn rows(&mut self, block: &str) -> Result<(usize, Vec<&'a str>), ParseError> {
        let first_line = self.line + 1;
        let mut rows: Vec<&str> = Vec::new();
        loop {
            match self.next_line() {
                Some(line) if line.trim() == "end" => break,
                Some(line) => rows.push(line.trim_end()),
                None => {
                    return self.error(format!("the file ended before the `end` of `{block}`"));
                }
            }
        }

        // The indentation every row shares belongs to the file, not the art.
        // Where that's done with tabs, any spaces after them are empty pixels.
        let indented = || rows.iter().filter(|row| !row.is_empty());
        let tabs = indented()
            .map(|row| &row[..row.len() - row.trim_start_matches('\t').len()])
            .reduce(common_prefix)
            .unwrap_or("");
        let indent = if tabs.is_empty() {
            indented()
                .map(|row| &row[..row.len() - row.trim_start().len()])
                .reduce(common_prefix)
                .unwrap_or("")
        } else {
            tabs
        };
        let rows = rows
            .iter()
            .map(|row| row.strip_prefix(indent).unwrap_or(""))
            .collect();
        Ok((first_line, rows))
    }

    /// Reads rows of pixel art up to `end`.
    fn sprite(&mut self) -> Result<Sprite, ParseError> {
        let (first_line, rows) = self.rows("sprite")?;

        for (i, row) in rows.iter().enumerate() {
            for character in row.chars().filter(|&c| c != ' ') {
                if character.is_whitespace() {
                    self.line = first_line + i;
                    return self.error("indent sprite rows alike, and use spaces for empty pixels");
                }
                if !self.used_colors.iter().any(|&(used, _)| used == character) {
                    self.used_colors.push((character, first_line + i));
                }
            }
        }

        let width = rows
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0);
        let height = rows.len();
        if width == 0 {
            return self.error("the sprite is empty");
        }
        if width > MAX_SPRITE_SIZE || height > MAX_SPRITE_SIZE {
            return self.error(format!(
                "a sprite can be at most {MAX_SPRITE_SIZE} pixels wide and tall"
            ));
        }
        let pixels = rows
            .iter()
            .flat_map(|row| {
                let padded = row.chars().chain(std::iter::repeat(' '));
                padded.take(width).map(|c| (c != ' ').then_some(c))
            })
            .collect();

        Ok(Sprite {
            width,
            height,
            pixels,
        })
    }
}

/// How big an object is for touching: its solid box if it was given a size,
/// and otherwise what it looks like.
pub fn size(object: &Object) -> Option<(f32, f32)> {
    if let Some(Collider::Box { width, height }) = object.collider {
        return Some((width, height));
    }
    if let Some(sprite) = &object.sprite {
        return Some((sprite.width as f32, sprite.height as f32));
    }
    let map = object.tilemap.as_ref()?;
    let tile = map.tiles.first()?;
    Some((
        (map.width * tile.width) as f32,
        (map.height * tile.height) as f32,
    ))
}

/// Parses `<x>, <y>`.
fn pair(text: &str) -> Option<(f32, f32)> {
    let (x, y) = text.split_once(',')?;
    Some((number(x.trim())?, number(y.trim())?))
}

fn number(text: &str) -> Option<f32> {
    text.parse().ok().filter(|n: &f32| n.is_finite())
}

fn common_prefix<'a>(a: &'a str, b: &'a str) -> &'a str {
    let length = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
    // Indentation can include multi-byte spaces.
    &a[..a.floor_char_boundary(length)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "game
\tname Demo Game
\tauthor Someone
\tcolors
\t\tbackground is 000000
\t\t1 is D53642
\tend

\tscene Main Menu
\t\tobject Player
\t\t\tposition at -3, 4.5
\t\t\tsprite
\t\t\t\t x

\t\t\t\t1 x
\t\t\tend
\t\tend
\t\ton event frame
\t\t\twhen left key
\t\t\t\tmove Player by -1, 0
\t\t\t\tmove Far Marker by 2, 3
\t\t\tend
\t\t\tmove camera to Player's x, Far Marker's y
\t\tend
\t\tobject Far Marker
\t\tend
\tend

\tstart with Main Menu
end
";

    #[test]
    fn parses_a_game() {
        let game: Game = GAME.parse().unwrap();
        assert_eq!(game.name, "Demo Game");
        assert_eq!(game.author.as_deref(), Some("Someone"));
        assert_eq!(game.start, 0);
        assert_eq!(game.background, Some(0x000000));
        assert_eq!(
            game.colors,
            HashMap::from([('1', 0xd53642), ('x', 0xffffff)])
        );
        assert_eq!(game.scenes[0].name, "Main Menu");

        let [player, marker] = &game.scenes[0].objects[..] else {
            panic!("expected two objects");
        };
        assert_eq!(player.position, (-3.0, 4.5));
        assert_eq!(
            player.sprite,
            Some(Sprite {
                width: 3,
                height: 3,
                pixels: [" x ", "   ", "1 x"]
                    .concat()
                    .chars()
                    .map(|c| (c != ' ').then_some(c))
                    .collect(),
            })
        );
        assert_eq!(marker.position, (0.0, 0.0));
        assert_eq!(marker.sprite, None);
        assert_eq!(marker.collider, None);
        let step = |object, x, y| Action::Move {
            target: Target::Object(object),
            mode: Mode::By,
            x: Value::Number(x),
            y: Value::Number(y),
        };
        assert_eq!(
            game.scenes[0].bindings,
            [Binding {
                when: When::Held(Key::Left),
                actions: vec![step(0, -1.0, 0.0), step(1, 2.0, 3.0)],
            }]
        );
        assert_eq!(
            game.scenes[0].every_frame,
            [Action::Move {
                target: Target::Camera,
                mode: Mode::To,
                x: Value::Property(Target::Object(0), Axis::X),
                y: Value::Property(Target::Object(1), Axis::Y),
            }]
        );
    }

    #[test]
    fn colliders_default_to_the_size_of_the_sprite() {
        let source = GAME
            .replacen("\t\t\tsprite\n", "\t\t\tcollider\n\t\t\tsprite\n", 1)
            .replacen(
                "object Far Marker\n",
                "object Far Marker\n\t\t\tcollider 8, 2.5\n",
                1,
            );
        let game: Game = source.parse().unwrap();
        let sizes: Vec<_> = game.scenes[0].objects.iter().map(|o| o.collider).collect();
        let size = |width, height| Some(Collider::Box { width, height });
        assert_eq!(sizes, [size(3.0, 3.0), size(8.0, 2.5)]);

        for (to, message) in [
            ("collider", "has no sprite"),
            ("collider 0, 2", "collider <width>"),
        ] {
            let source = source.replacen("collider 8, 2.5", to, 1);
            let error = source.parse::<Game>().unwrap_err();
            assert!(error.message.contains(message), "{error}");
        }
    }

    const TILEMAP: &str = "game
name Tiles
scene one
    object floor
        tilemap
            map
                ab
                 a
            end
            tiles
                a is
                    xx
                end
                b is
                    x
                end
            end
        end
        collider
    end
end
start with one
end
";

    #[test]
    fn parses_a_tilemap() {
        let game: Game = TILEMAP.parse().unwrap();
        let floor = &game.scenes[0].objects[0];
        assert_eq!(floor.collider, Some(Collider::Tiles));
        let map = floor.tilemap.as_ref().unwrap();
        assert_eq!((map.width, map.height), (2, 2));
        assert_eq!(map.cells, [Some(0), Some(1), None, Some(0)]);
        // The narrower tile is padded out.
        assert_eq!((map.tiles[1].width, map.tiles[1].height), (2, 1));
        assert_eq!(map.tiles[1].pixels, [Some('x'), None]);
    }

    #[test]
    fn spaces_after_tabs_are_part_of_the_picture() {
        let source = "game\nname T\nscene s\nobject o\n\tsprite\n\t\t x\n\t\t x\n\tend\nend\nend\nstart with s\nend";
        let game: Game = source.parse().unwrap();
        let sprite = game.scenes[0].objects[0].sprite.as_ref().unwrap();
        assert_eq!(sprite.pixels, [None, Some('x'), None, Some('x')]);
    }

    #[test]
    fn reports_tilemap_mistakes() {
        for (from, to, line, message) in [
            ("ab\n", "ac\n", 7, "no tile named `c`"),
            ("b is", "a is", 14, "given twice"),
            ("b is", "bee is", 14, "expected `<character> is`"),
        ] {
            let source = TILEMAP.replacen(from, to, 1);
            let error = source.parse::<Game>().unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(message), "{error}");
        }
    }

    #[test]
    fn reports_mistakes_in_variables_text_and_touches() {
        let source = "game
name T
variables
    coins is 0
end
scene s
    object coin
        collectible by dot
            change coins by 1
        end
        collider 1, 1
    end
    object dot
        collider 1, 1
    end
    object label
        text Coins: {coins}
        font 8px
    end
end
start with s
end";
        source.parse::<Game>().unwrap();
        for (from, to, line, message) in [
            ("coins is 0", "coins is none", 4, "<name> is <number>"),
            ("by dot", "by nobody", 8, "no object `nobody`"),
            ("by dot", "by coin", 8, "can't touch itself"),
            ("by dot", "by label", 8, "needs a sprite"),
            (
                "by dot",
                "by dot when gems is 1",
                8,
                "no variable named `gems`",
            ),
            ("change coins", "change gems", 9, "no variable named `gems`"),
            ("change coins by 1", "go to nowhere", 9, "no scene named"),
            ("{coins}", "{gems}", 17, "no variable named `gems`"),
            ("{coins}", "{coins", 17, "matching `}`"),
            ("8px", "9px", 18, "font sizes are"),
        ] {
            let error = source.replacen(from, to, 1).parse::<Game>().unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(message), "{error}");
        }
    }

    #[test]
    fn parses_every_kind_of_event() {
        let source = "game
name T
variables
    n is 0
end
scene s
    on event start
        set n to 1
    end
    on event every 0.5 seconds
        change n by 1
    end
    on event frame
        when space key pressed
        end
        when w key
        end
        when n is at most 3
        end
    end
end
start with s
end";
        let game: Game = source.parse().unwrap();
        let scene = &game.scenes[0];
        assert_eq!(scene.on_start.len(), 1);
        assert_eq!(scene.timers[0].seconds, 0.5);
        let whens: Vec<When> = scene.bindings.iter().map(|b| b.when).collect();
        assert_eq!(
            whens,
            [
                When::Pressed(Key::Space),
                When::Held(Key::Character('w')),
                When::Is(Condition {
                    variable: 0,
                    comparison: Comparison::AtMost,
                    value: Value::Number(3.0),
                }),
            ]
        );
        for (from, to, line, message) in [
            ("0.5 seconds", "0 seconds", 10, "at least 0.01"),
            ("w key", "W key", 16, "no `W` key"),
            ("when n is", "when m is", 18, "no variable named `m`"),
            (
                "on event start",
                "on event begin",
                7,
                "expected `on event start`",
            ),
        ] {
            let error = source.replacen(from, to, 1).parse::<Game>().unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(message), "{error}");
        }
    }

    #[test]
    fn accepts_windows_line_endings_and_a_byte_order_mark() {
        let windows = format!("\u{feff}{}", GAME.replace('\n', "\r\n"));
        assert_eq!(windows.parse::<Game>(), GAME.parse());
    }

    #[test]
    fn reports_mistakes_with_their_line() {
        for (from, to, line, message) in [
            ("camera to", "camera at", 23, "move <object>"),
            (
                "Player's x",
                "Player's z",
                23,
                "no variable named `Player's z`",
            ),
            ("Far Marker's y", "Nobody's y", 23, "no object `Nobody`"),
            ("is D53642", "is red", 6, "1 is RRGGBB"),
            ("1 is", "one is", 6, "one character"),
            ("1 is D53642", "background is FFFFFF", 6, "given twice"),
            ("game\n", "", 1, "must begin"),
            ("at -3, 4.5", "at -3", 11, "position at"),
            ("\t\t\t\t1 x", "\t\t\t\t1 o", 15, "no color named `o`"),
            ("with Main Menu", "with Credits", 29, "no scene named"),
            ("object Far", "thing Far", 25, "unexpected `thing`"),
            (
                "object Far Marker",
                "object Player",
                25,
                "already has an object",
            ),
            ("on event frame", "on event stop", 18, "not `on event stop`"),
            ("left key", "jump key", 19, "no `jump` key"),
            ("by -1, 0", "-1, 0", 20, "move <object>"),
            ("move Player", "move Nobody", 20, "no object `Nobody`"),
            (
                "start with",
                "scene Main Menu\n\tstart with",
                29,
                "already a scene",
            ),
            ("\nend\n", "\n", 29, "file ended"),
            ("\tname Demo Game\n", "", 29, "no `name`"),
        ] {
            let error = GAME.replacen(from, to, 1).parse::<Game>().unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(message), "{error}");
        }
    }
}
