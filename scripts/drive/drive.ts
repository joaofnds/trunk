#!/usr/bin/env bun

import { existsSync } from "node:fs";
import { resolve } from "node:path";
import type { Target } from "../../src/drive-gestures.js";
import { DriveError, type DriveRequest, Instance } from "./client.js";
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

function hook(name: "dismissPicker" | "links" | "menu" | "picker"): Run {
	return () => {
		exactly(line, 0);
		return instance().hook(name);
	};
}

function request(count: number, body: () => DriveRequest): Run {
	return () => {
		exactly(line, count);
		return instance().request(body());
	};
}

function word(place: number): string {
	const given = words[place];
	if (given === undefined) {
		throw new UsageError(`${verb} takes more than ${words.length} arguments`);
	}

	return given;
}

function target(): Target {
	const { within, starting } = options;
	return { role: word(0), name: word(1), within, starting };
}

function distance(): { dx: number; dy: number } {
	return { dx: number(word(2)), dy: number(word(3)) };
}

type Run = () => Promise<unknown>;

interface Verb {
	readonly takes: string;
	readonly run: Run;
}

const CONTROL = "<role> <name> [--in <landmark>] [--starting]";

const VERBS: ReadonlyMap<string, Verb> = new Map<string, Verb>(
	Object.entries({
		launch: {
			takes: "<binary> <repository>",
			run: async () => {
				exactly(line, 2);
				const launched = await launch(
					{ binary: resolve(word(0)), repo: repository(word(1)) },
					DEADLINE_MS,
				);

				return launched.dir;
			},
		},
		relaunch: {
			takes: "<binary>",
			run: async () => {
				exactly(line, 1);
				const next = await relaunch(instance(), resolve(word(0)), DEADLINE_MS);

				return next.dir;
			},
		},
		ping: {
			takes: "",
			run: async () => {
				const started = performance.now();
				await instance().request({ op: "ping" });

				return `${(performance.now() - started).toFixed(2)}ms`;
			},
		},
		rows: { takes: "", run: () => instance().commitRows() },
		eval: {
			takes: "<script>",
			run: () => instance().evaluate(words.join(" ")),
		},
		until: {
			takes: "<script that answers null until it is time>",
			run: () => instance().until(words.join(" ")),
		},
		invoke: {
			takes: "<command> [<arguments as JSON>]",
			run: () => {
				const command = word(0);
				return instance().invoke(command, JSON.parse(words[1] ?? "{}"));
			},
		},
		click: {
			takes: `${CONTROL} [--with <key>+<key>] [--times <count>] [--middle]`,
			run: () => instance().click(target(), options),
		},
		hover: { takes: CONTROL, run: () => instance().hover(target()) },
		context: {
			takes: CONTROL,
			run: () => instance().hook("context", target()),
		},
		drag: {
			takes:
				"<role> <name> <dx> <dy> [--in <landmark>] [--starting] [--with <key>+<key>]",
			run: () =>
				instance().drag(target(), { ...distance(), held: options.held }),
		},
		scroll: {
			takes: "<role> <name> <dx> <dy> [--in <landmark>] [--starting]",
			run: () => instance().scroll(target(), distance()),
		},
		select: {
			takes: "<from text> <to text> [--in <landmark>]",
			run: () => instance().select({ from: word(0), to: word(1) }, options),
		},
		type: {
			takes: "<role> <name> <text> [--in <landmark>] [--starting]",
			run: () => instance().type(target(), word(2)),
		},
		key: {
			takes: "<key, as Meta+z>",
			run: request(1, () => ({ op: "key", combo: word(0) })),
		},
		list: {
			takes: "<role>",
			run: () => {
				exactly(line, 1);
				return instance().hook("list", word(0));
			},
		},
		snapshot: {
			takes: "<png file>",
			run: request(1, () => ({ op: "snapshot", path: resolve(word(0)) })),
		},
		capture: {
			takes: "<png file>",
			run: request(1, () => ({ op: "capture", path: resolve(word(0)) })),
		},
		alert: { takes: "", run: request(0, () => ({ op: "alert" })) },
		drawing: { takes: "", run: request(0, () => ({ op: "drawing" })) },
		feature: {
			takes: "<name of a WebKit feature>",
			run: request(1, () => ({ op: "feature", name: word(0) })),
		},
		press: {
			takes: "<button of the dialog>",
			run: () => instance().request({ op: "press", button: words.join(" ") }),
		},
		menu: { takes: "", run: hook("menu") },
		choose: {
			takes: "<menu item> [<item of its submenu>...]",
			run: () => instance().hook("choose", ...words),
		},
		"menu-bar": {
			takes: "<menu> <item>...",
			run: () => instance().request({ op: "menu-bar", path: words }),
		},
		picker: { takes: "", run: hook("picker") },
		pick: {
			takes: "<folder>",
			run: () => {
				exactly(line, 1);
				return instance().hook("pick", repository(word(0)));
			},
		},
		"dismiss-picker": { takes: "", run: hook("dismissPicker") },
		links: { takes: "", run: hook("links") },
		clipboard: { takes: "", run: request(0, () => ({ op: "clipboard" })) },
		"set-clipboard": {
			takes: "<text>",
			run: request(1, () => ({ op: "set-clipboard", text: word(0) })),
		},
		resize: {
			takes: "<width> <height>",
			run: request(2, () => ({
				op: "resize",
				width: number(word(0)),
				height: number(word(1)),
			})),
		},
		activate: {
			takes: "",
			run: request(0, () => ({ op: "active", active: true })),
		},
		deactivate: {
			takes: "",
			run: request(0, () => ({ op: "active", active: false })),
		},
		quit: { takes: "", run: request(0, () => ({ op: "quit", discard: true })) },
	}),
);

async function run(): Promise<unknown> {
	const asked = verb === undefined ? undefined : VERBS.get(verb);
	if (!asked) {
		const verbs = Array.from(VERBS, ([name, { takes }]) =>
			`  ${name} ${takes}`.trimEnd(),
		);
		throw new UsageError(["usage: drive.ts <verb>", ...verbs].join("\n"));
	}

	return asked.run();
}

/** Page text can hold a commit summary's escape bytes, C0 and C1 alike, which
 *  would drive the terminal. */
function printable(text: string): string {
	return Array.from(text, (character) => {
		const code = character.charCodeAt(0);
		const control =
			(code < 0x20 && character !== "\n" && character !== "\t") ||
			(code >= 0x7f && code <= 0x9f);

		return control ? `\\u${code.toString(16).padStart(4, "0")}` : character;
	}).join("");
}

try {
	const answer = await run();
	const value = answer ?? null;
	console.log(
		printable(typeof value === "string" ? value : JSON.stringify(value)),
	);
} catch (error) {
	if (!(error instanceof UsageError || error instanceof DriveError)) {
		throw error;
	}

	console.error(printable(error.message));
	process.exit(error instanceof UsageError ? 2 : 1);
}
