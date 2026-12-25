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

function hook(name: keyof Window["__trunkDrive"], count: number): Verb {
	return () => {
		exactly(line, count);
		return instance().hook(name, ...words);
	};
}

function request(count: number, body: () => DriveRequest): Verb {
	return () => {
		exactly(line, count);
		return instance().request(body());
	};
}

function target(): Target {
	const [role, name] = words;
	const { within, starting } = options;
	return { role, name, within, starting };
}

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
	if (!(error instanceof UsageError || error instanceof DriveError)) {
		throw error;
	}

	console.error(printable(error.message));
	process.exit(error instanceof UsageError ? 2 : 1);
}
