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

function target(): Target {
	const [role, name] = words;
	const { within, starting } = options;
	return { role, name, within, starting };
}

function distance(): { dx: number; dy: number } {
	return { dx: number(words[2]), dy: number(words[3]) };
}

type Run = () => Promise<unknown>;

interface Verb {
	readonly takes: string;
	readonly run: Run;
}

const CONTROL = "<role> <name> [--in <landmark>] [--starting]";

const VERBS: Readonly<Record<string, Verb>> = {
	launch: {
		takes: "<binary> <repository>",
		run: async () => {
			exactly(line, 2);
			const launched = await launch(
				{ binary: resolve(words[0]), repo: repository(words[1]) },
				DEADLINE_MS,
			);

			return launched.dir;
		},
	},
	relaunch: {
		takes: "<binary>",
		run: async () => {
			exactly(line, 1);
			const next = await relaunch(instance(), resolve(words[0]), DEADLINE_MS);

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
		run: () => instance().invoke(words[0], JSON.parse(words[1] ?? "{}")),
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
		run: () => instance().drag(target(), { ...distance(), held: options.held }),
	},
	scroll: {
		takes: "<role> <name> <dx> <dy> [--in <landmark>] [--starting]",
		run: () => instance().scroll(target(), distance()),
	},
	select: {
		takes: "<from text> <to text> [--in <landmark>]",
		run: () => instance().select({ from: words[0], to: words[1] }, options),
	},
	type: {
		takes: "<role> <name> <text> [--in <landmark>] [--starting]",
		run: () => instance().type(target(), words[2]),
	},
	key: {
		takes: "<key, as Meta+z>",
		run: request(1, () => ({ op: "key", combo: words[0] })),
	},
	list: {
		takes: "<role>",
		run: () => {
			exactly(line, 1);
			return instance().hook("list", words[0]);
		},
	},
	snapshot: {
		takes: "<png file>",
		run: request(1, () => ({ op: "snapshot", path: resolve(words[0]) })),
	},
	alert: { takes: "", run: request(0, () => ({ op: "alert" })) },
	drawing: { takes: "", run: request(0, () => ({ op: "drawing" })) },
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
			return instance().hook("pick", repository(words[0]));
		},
	},
	"dismiss-picker": { takes: "", run: hook("dismissPicker") },
	links: { takes: "", run: hook("links") },
	clipboard: { takes: "", run: request(0, () => ({ op: "clipboard" })) },
	"set-clipboard": {
		takes: "<text>",
		run: request(1, () => ({ op: "set-clipboard", text: words[0] })),
	},
	resize: {
		takes: "<width> <height>",
		run: request(2, () => ({
			op: "resize",
			width: number(words[0]),
			height: number(words[1]),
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
};

async function run(): Promise<unknown> {
	const asked =
		verb !== undefined && Object.hasOwn(VERBS, verb) ? VERBS[verb] : undefined;
	if (!asked) {
		const verbs = Object.entries(VERBS).map(([name, { takes }]) =>
			`  ${name} ${takes}`.trimEnd(),
		);
		throw new UsageError(["usage: drive.ts <verb>", ...verbs].join("\n"));
	}

	return asked.run();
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
