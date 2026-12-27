# Awesome

A game engine made for my girlfriend.

A game is a single text file. You describe what things look like and what they do,
and the engine plays it. No Rust required.

- [Running a game](#running-a-game)
- [Your first game](#your-first-game)
- [How game files work](#how-game-files-work)
- [The game](#the-game)
- [Objects](#objects)
- [Events](#events)
- [Actions](#actions)
- [Touching things](#touching-things)
- [Working on the engine](#working-on-the-engine)

## Running a game

You need [Rust](https://rustup.rs). From the project folder:

```sh
cargo run                  # plays game.txt
cargo run -- other.txt     # plays another file
```

To get an `awesome` command that works from any folder, install it once:

```sh
cargo install --path .
awesome game.txt
```

Run the install again after changing the engine. Changing a game file doesn't need it.

Press Escape or close the window to quit.

## Your first game

```text
game
	name My First Game
	author Me

	colors
		background is 1B1740
		p is FF8FAB
		c is FFD166
	end

	variables
		hearts is 0
	end

	scene meadow
		object player
			position at 0, 0
			collider
			sprite
				 pp
				pppp
				pppp
				 pp
			end
		end

		object heart
			position at 30, 0
			collectible by player
				change hearts by 1
			end
			sprite
				c c
				ccc
				 c
			end
		end

		object score
			position at 4, 4
			text Hearts: {hearts}
			pinned
		end

		on event frame
			when left key
				move player by -1, 0
			end
			when right key
				move player by 1, 0
			end
			when up key
				move player by 0, -1
			end
			when down key
				move player by 0, 1
			end

			move camera to player's x, player's y
		end
	end

	start with meadow
end
```

Save it as `first.txt`, run `awesome first.txt`, and walk right with the arrow keys to
pick up the heart.

## How game files work

- Write one statement per line. Blocks such as `scene` and `object` close with `end`.
- Indentation is up to you, except inside pictures (`sprite`, tiles and `map`).
- Names are case-sensitive and may contain spaces, like `main menu`.
- There are no comments.
- If something is wrong, the engine tells you which line, for example
  `game.txt: line 12: there is no color named 'q'`.

Distances are in **sprite pixels**, the little squares your art is made of. Each is drawn
3×3 on screen. The window starts at 640×480, which shows about 213×160 of them. `x` goes
right and `y` goes down.

## The game

Everything goes between `game` and its `end`:

| Statement | Meaning |
| --- | --- |
| `name My Game` | The window title. Required. |
| `author Me` | Optional. |
| `colors` … `end` | The colors your pictures and text use. |
| `variables` … `end` | Numbers the game keeps track of. |
| `scene <name>` … `end` | A level or screen. A game can have several. |
| `start with <scene>` | The first scene to show. Required. |

### Colors

```text
colors
	background is 000000
	1 is D53642
	r is FFA600
end
```

Each color is written as `RRGGBB` in hex. A color's name is a single character, which you
then draw with. `background` is the color behind everything, and is dark purple if you
leave it out. `x` is white unless you define it.

### Variables

```text
variables
	coins is 0
	speed is 1.5
end
```

Each starts at the number given. Variables are shared by every scene and keep their values
when the scene changes. A name can't be a number or contain `{`, `}` or `'s`.

## Objects

A scene is made of objects. Later objects are drawn on top of earlier ones.

```text
object player
	position at 8, 8
	collider
	sprite
		 11
		1111
	end
end
```

Each object in a scene needs its own name. `camera` is taken.

`position at x, y` places the object's **top left corner**. It defaults to `0, 0`, which is
in the middle of the window until the camera moves.

An object looks like one of a `sprite`, a `tilemap` or `text`, or nothing at all.

### Sprites

A picture drawn with your colors. Each character is one pixel of that color, and a space is
see-through.

```text
sprite
	  1  1

	1      1
	 111111
end
```

If you indent with tabs, any spaces after the tabs are part of the picture.

### Tilemaps

A big picture built from small repeated ones, good for rooms and levels.

```text
tilemap
	tiles
		w is
			3333
			3333
			3333
			3333
		end
	end
	map
		wwwww
		w   w
		wwwww
	end
end
```

`tiles` gives each tile a one-character name. `map` places them, one character per tile,
and spaces are left empty. Smaller tiles are padded on the right and bottom to the size of
the largest.

### Text

```text
object counter
	position at 4, 4
	text Coins: {coins}
	font 8px
	color r
	pinned
end
```

- `text` shows one line. `{name}` is replaced by that variable's value.
- `font` is `4px`, `8px` (the default) or `16px`, the height in sprite pixels. The `4px`
  font only has capital letters.
- `color` picks one of your colors. Text is white without it.

### Pinned objects

`pinned` keeps an object in place on screen while the camera moves, which is useful for
scores. Its `position` is measured from the top left of the window. Pinned objects can't
collide or be touched.

### Colliders

`collider` makes an object solid, so that other solid objects can't walk through it.

| Statement | Solid area |
| --- | --- |
| `collider` on a sprite | A box the size of the sprite, empty pixels included. |
| `collider` on a tilemap | Every tile that's placed. |
| `collider 8, 4` | A box that wide and tall, from the object's position. |

The last form also works without a picture, to make an invisible wall.

## Events

Events go inside a scene and say when actions happen.

| Event | When it runs |
| --- | --- |
| `on event start` | Once, as the scene begins. |
| `on event frame` | Every frame. |
| `on event every 2 seconds` | Every time that long has passed. Also `every 1 second`. |

```text
on event start
	set time to 30
end

on event every 1 second
	change time by -1
end

on event frame
	when left key
		move player by -1, 0
	end
	when space key pressed
		change jumps by 1
	end
	when time is at most 0
		go to game over
	end
	move camera to player's x, player's y
end
```

A scene can have several of each. A timer needs at least `0.01` seconds, and starts again
when its scene does.

### When

`when` blocks go inside `on event frame`:

| Block | When it runs |
| --- | --- |
| `when a key` | Every frame the key is held. |
| `when a key pressed` | Once each time the key goes down. |
| `when coins is 3` | Every frame the variable equals that. |
| `when coins is at least 3` | Every frame it's that or more. |
| `when coins is at most 3` | Every frame it's that or less. |

The keys are `left`, `right`, `up`, `down`, `space`, `enter`, lowercase letters and digits.
Escape always quits.

### Order

Each frame, the engine runs `on event start` (first frame only), then the `when` blocks,
then the other frame actions, then timers, then checks what's touching. That way a camera
that follows the player never lags behind.

## Actions

| Action | What it does |
| --- | --- |
| `move <object> by x, y` | Moves it that far, stopping at colliders. |
| `move <object> to x, y` | Puts it there, ignoring colliders. |
| `set <variable> to <value>` | Gives a variable a new value. |
| `change <variable> by <value>` | Adds to a variable. Use a negative number to subtract. |
| `go to <scene>` | Starts a scene from the beginning. |

Wherever a number goes in an action, you can also use a variable's name, `<object>'s x` or
`<object>'s y`.

**The camera** can be moved like an object. It's the point shown in the middle of the
window, and starts at `0, 0` in each scene.

**Speed.** In `on event frame` and its `when` blocks, `move … by` amounts are sprite pixels
per 60th of a second, so `1, 0` is 60 pixels a second on any computer. In `on event start`,
timers, `collectible` and `goal`, a move happens once, by exactly that amount. `set` and `change`
are never scaled: a `change` in a `when … key` block happens every frame the key is held.
Use `key pressed` to change something once.

`go to` ends the current scene right away, so actions after it don't run. The new scene's
objects are back where they started; variables are not reset.

## Touching things

An object can react when another one touches it.

```text
object coin
	collectible by player
		change coins by 1
	end
	sprite
		22
		22
	end
end

object door
	goal for player when coins is at least 3
		go to you win
	end
	sprite
		4444
		4444
	end
end
```

- A **collectible** runs its actions and disappears.
- A **goal** stays, and runs its actions each time it's touched again after being left.

Either one can have a condition: `when <variable> is <value>`,
`is at least <value>` or `is at most <value>`. An object can have one `collectible` or `goal`.

Both objects need a sprite, a tilemap or a sized `collider`. Two solid objects only have to
meet edge to edge; otherwise they have to overlap.

## Working on the engine

```sh
cargo test
cargo clippy --all-targets
```

| File | Contents |
| --- | --- |
| `src/game.rs` | The game file language: data types and parser. |
| `src/engine.rs` | Plays a game: events, collisions, touching. |
| `src/renderer/` | A small 2D renderer built on `wgpu`, with the built-in font. |
| `src/main.rs` | The `awesome` command. |
