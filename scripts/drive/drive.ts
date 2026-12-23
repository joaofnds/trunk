#!/usr/bin/env bun
/**
 * Drives a drive instance of Trunk, built by `just drive-build`, from a shell.
 * `launch` prints the instance's directory; every other
 * verb reads it from TRUNK_DRIVE_DIR. A control is named by its role and the
 * name a user reads on it (src/drive-gestures.ts), as `click button Commit`;
 * quote a name or text that holds spaces. A name the page shows twice is
 * told apart by the landmark it sits in, as `--in complementary` for the
 * branch sidebar. A menu item is named by its label
 * and the label of each menu above it, one argument per level, as
 * `choose "Reset..." Soft` or `menu-bar Edit Find`.
 *
 * Usage:
 *   bun scripts/drive/drive.ts launch <binary> <repository path, or tailnet://<machine><absolute path>>
 *   bun scripts/drive/drive.ts ping | rows | alert | drawing | quit
 *   bun scripts/drive/drive.ts eval <expression>
 *   bun scripts/drive/drive.ts until <expression>
 *   bun scripts/drive/drive.ts invoke <command> [<json arguments>]
 *   bun scripts/drive/drive.ts click <role> <name> [--in <landmark role>]
 *   bun scripts/drive/drive.ts context <role> <name> [--in <landmark role>]
 *   bun scripts/drive/drive.ts type <role> <name> <text> [--in <landmark role>]
 *   bun scripts/drive/drive.ts key <key, as Escape or Meta+Enter>
 *   bun scripts/drive/drive.ts chord <modifiers and a letter, as Meta+Shift+z, pressed through AppKit>
 *   bun scripts/drive/drive.ts list <role>
 *   bun scripts/drive/drive.ts snapshot <png path>
 *   bun scripts/drive/drive.ts press <button title>
 *   bun scripts/drive/drive.ts menu
 *   bun scripts/drive/drive.ts choose <label> [<label of the item in its submenu>...]
 *   bun scripts/drive/drive.ts menu-bar <menu title> <item title> [...]
 *   bun scripts/drive/drive.ts picker | dismiss-picker
 *   bun scripts/drive/drive.ts pick <path, or tailnet://<machine><absolute path>>
 */

import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { type DriveRequest, Instance } from "./client.js";
import {
	type CommandLine,
	hookArguments,
	parse,
	repository,
	UsageError,
} from "./command-line.js";
import { launch } from "./launch.js";

const DEADLINE_MS = 60_000;

let line: CommandLine;
try {
	line = parse(process.argv.slice(2));
} catch (error) {
	if (!(error instanceof UsageError)) throw error;
	console.error(error.message);
	process.exit(2);
}
const { verb, words } = line;

function instance(): Instance {
	const dir = process.env.TRUNK_DRIVE_DIR;
	if (!dir)
		throw new UsageError("set TRUNK_DRIVE_DIR to the directory launch printed");
	if (!existsSync(dir))
		throw new UsageError(
			`${dir} is gone: an instance removes it when it quits, and it quits after 15 minutes without a request`,
		);

	return new Instance(dir, DEADLINE_MS);
}

/** A verb that calls the page's hook `name` with exactly `count` words. */
function hook(name: keyof Window["__trunkDrive"], count: number): Verb {
	return () => instance().hook(name, ...hookArguments(line, count));
}

/** A verb that sends the instance what `body` makes of its words. */
function request(body: () => DriveRequest): Verb {
	return () => instance().request(body());
}

type Verb = () => Promise<unknown>;

const VERBS: Readonly<Record<string, Verb>> = {
	launch: async () => {
		const [binary, repo] = words;
		const launched = await launch(
			resolve(binary),
			repository(repo),
			DEADLINE_MS,
		);

		return launched.dir;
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
	click: hook("click", 2),
	context: hook("context", 2),
	type: hook("type", 3),
	key: hook("key", 1),
	list: hook("list", 1),
	snapshot: request(() => ({ op: "snapshot", path: resolve(words[0]) })),
	alert: request(() => ({ op: "alert" })),
	drawing: request(() => ({ op: "drawing" })),
	press: request(() => ({ op: "press", button: words.join(" ") })),
	menu: hook("menu", 0),
	choose: () => instance().hook("choose", ...words),
	"menu-bar": request(() => ({ op: "menu-bar", path: words })),
	chord: request(() => ({ op: "chord", chord: words[0] })),
	picker: hook("picker", 0),
	pick: () => {
		if (words.length !== 1) {
			throw new UsageError("pick takes 1 argument, the path to answer with");
		}

		return instance().hook("pick", repository(words[0]));
	},
	"dismiss-picker": hook("dismissPicker", 0),
	quit: request(() => ({ op: "quit", discard: true })),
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
	const value = await run();
	console.log(
		printable(typeof value === "string" ? value : JSON.stringify(value)),
	);
} catch (error) {
	if (!(error instanceof UsageError)) throw error;
	console.error(error.message);
	process.exit(2);
}
