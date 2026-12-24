#!/usr/bin/env bun
/**
 * Drives a drive instance of Trunk, built by `just drive-build`, from a shell.
 * `launch` prints the instance's directory; every other
 * verb reads it from TRUNK_DRIVE_DIR. A control is named by its role and the
 * name a user reads on it (src/drive-gestures.ts), as `click button Commit`;
 * quote a name or text that holds spaces. The role `text` stands for a stretch of
 * text no control names, as `click text "let sum"`. A name the page shows twice
 * is told apart by the landmark it sits in, as `--in complementary` for the
 * branch sidebar, and `--starting` takes the start of a name in place of all of
 * it. A menu item is named by its label and the label of each menu above it, one
 * argument per level, as `choose "Reset..." Soft` or `menu-bar Edit Find`.
 *
 * Usage:
 *   bun scripts/drive/drive.ts launch <binary> <repository path, or tailnet://<machine><absolute path>>
 *   bun scripts/drive/drive.ts relaunch <binary>
 *   bun scripts/drive/drive.ts ping | rows | alert | drawing | quit
 *   bun scripts/drive/drive.ts eval <expression>
 *   bun scripts/drive/drive.ts until <expression>
 *   bun scripts/drive/drive.ts invoke <command> [<json arguments>]
 *   bun scripts/drive/drive.ts click <role> <name> [--with <modifiers, as Shift+Meta>] [--times <2 for a double click>] [--middle] [which]
 *   bun scripts/drive/drive.ts hover <role> <name> [which]
 *   bun scripts/drive/drive.ts context <role> <name> [which]
 *   bun scripts/drive/drive.ts drag <role> <name> <pixels right> <pixels down> [--with <modifiers>] [which]
 *   bun scripts/drive/drive.ts scroll <role> <name> <pixels right> <pixels down> [which]
 *   bun scripts/drive/drive.ts select <first text> <last text> [--in <landmark role>]
 *   bun scripts/drive/drive.ts type <role> <name> <text> [which]
 *     where [which] is [--in <landmark role>] [--starting]
 *   bun scripts/drive/drive.ts key <key, as Escape, ArrowDown or Meta+Shift+z>
 *   bun scripts/drive/drive.ts list <role>
 *   bun scripts/drive/drive.ts snapshot <png path>
 *   bun scripts/drive/drive.ts press <button title>
 *   bun scripts/drive/drive.ts menu
 *   bun scripts/drive/drive.ts choose <label> [<label of the item in its submenu>...]
 *   bun scripts/drive/drive.ts menu-bar <menu title> <item title> [...]
 *   bun scripts/drive/drive.ts picker | dismiss-picker
 *   bun scripts/drive/drive.ts pick <path, or tailnet://<machine><absolute path>>
 *   bun scripts/drive/drive.ts clipboard | links
 *   bun scripts/drive/drive.ts set-clipboard <text>
 *   bun scripts/drive/drive.ts resize <width> <height>
 *   bun scripts/drive/drive.ts activate | deactivate
 */

import { existsSync } from "node:fs";
import { resolve } from "node:path";
import type { Target } from "../../src/drive-gestures.js";
import { type DriveRequest, Instance } from "./client.js";
import {
	type CommandLine,
	exactly,
	number,
	parse,
	repository,
	UsageError,
} from "./command-line.js";
import { launch, relaunch } from "./launch.js";

const DEADLINE_MS = 60_000;

let line: CommandLine;
try {
	line = parse(process.argv.slice(2));
} catch (error) {
	if (!(error instanceof UsageError)) throw error;
	console.error(error.message);
	process.exit(2);
}
const { verb, words, options } = line;

function instance(): Instance {
	const dir = process.env.TRUNK_DRIVE_DIR;
	if (!dir) {
		throw new UsageError("set TRUNK_DRIVE_DIR to the directory launch printed");
	}
	if (!existsSync(dir)) {
		throw new UsageError(
			`${dir} is gone: an instance removes it when it quits, and it quits after 15 minutes without a request`,
		);
	}

	return new Instance(dir, DEADLINE_MS);
}

/** A verb that calls the page's hook `name` with exactly `count` words. */
function hook(name: keyof Window["__trunkDrive"], count: number): Verb {
	return () => {
		exactly(line, count);
		return instance().hook(name, ...words);
	};
}

/** A verb of exactly `count` words that sends the instance what `body` makes of
 *  them. */
function request(count: number, body: () => DriveRequest): Verb {
	return () => {
		exactly(line, count);
		return instance().request(body());
	};
}

/** The control the first two words and the options name. */
function target(): Target {
	const [role, name] = words;
	const { within, starting } = options;
	return { role, name, within, starting };
}

/** How far the third and fourth words say to go. */
function distance(): { dx: number; dy: number } {
	return { dx: number(words[2]), dy: number(words[3]) };
}

type Verb = () => Promise<unknown>;

const VERBS: Readonly<Record<string, Verb>> = {
	launch: async () => {
		const [binary, repo] = words;
		const launched = await launch(
			{ binary: resolve(binary), repo: repository(repo) },
			DEADLINE_MS,
		);

		return launched.dir;
	},
	relaunch: async () => {
		exactly(line, 1);
		const next = await relaunch(instance(), resolve(words[0]), DEADLINE_MS);

		return next.dir;
	},
	ping: async () => {
		const started = performance.now();
		await instance().request({ op: "ping" });

		return `${(performance.now() - started).toFixed(2)}ms`;
	},
	rows: () => instance().commitRows(),
	eval: () => instance().evaluate(words.join(" ")),
	until: () => instance().until(words.join(" ")),
	invoke: () => instance().invoke(words[0], JSON.parse(words[1] ?? "{}")),
	click: () => instance().click(target(), options),
	hover: () => instance().hover(target()),
	context: () => instance().hook("context", target()),
	drag: () => instance().drag(target(), { ...distance(), held: options.held }),
	scroll: () => instance().scroll(target(), distance()),
	select: () => instance().select({ from: words[0], to: words[1] }, options),
	type: () => instance().type(target(), words[2]),
	key: request(1, () => ({ op: "key", combo: words[0] })),
	list: hook("list", 1),
	snapshot: request(1, () => ({ op: "snapshot", path: resolve(words[0]) })),
	alert: request(0, () => ({ op: "alert" })),
	drawing: request(0, () => ({ op: "drawing" })),
	press: () => instance().request({ op: "press", button: words.join(" ") }),
	menu: hook("menu", 0),
	choose: () => instance().hook("choose", ...words),
	"menu-bar": () => instance().request({ op: "menu-bar", path: words }),
	picker: hook("picker", 0),
	pick: () => {
		exactly(line, 1);
		return instance().hook("pick", repository(words[0]));
	},
	"dismiss-picker": hook("dismissPicker", 0),
	links: hook("links", 0),
	clipboard: request(0, () => ({ op: "clipboard" })),
	"set-clipboard": request(1, () => ({ op: "set-clipboard", text: words[0] })),
	resize: request(2, () => ({
		op: "resize",
		width: number(words[0]),
		height: number(words[1]),
	})),
	activate: request(0, () => ({ op: "active", active: true })),
	deactivate: request(0, () => ({ op: "active", active: false })),
	quit: request(0, () => ({ op: "quit", discard: true })),
};

async function run(): Promise<unknown> {
	const asked =
		verb !== undefined && Object.hasOwn(VERBS, verb) ? VERBS[verb] : undefined;
	if (!asked) {
		throw new UsageError(`usage: drive.ts ${Object.keys(VERBS).join("|")}`);
	}

	return asked();
}

/** Page text can hold a commit summary's escape bytes, C0 and C1 alike, which
 *  would drive the terminal. */
function printable(text: string): string {
	return Array.from(text, (c) => {
		const code = c.charCodeAt(0);
		const control =
			(code < 0x20 && c !== "\n" && c !== "\t") ||
			(code >= 0x7f && code <= 0x9f);
		return control ? `\\u${code.toString(16).padStart(4, "0")}` : c;
	}).join("");
}

try {
	const answer = await run();
	const value = answer ?? null;
	console.log(
		printable(typeof value === "string" ? value : JSON.stringify(value)),
	);
} catch (error) {
	if (!(error instanceof UsageError)) throw error;
	console.error(error.message);
	process.exit(2);
}
