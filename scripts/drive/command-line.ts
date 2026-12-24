/**
 * How the drive CLI (scripts/drive/drive.ts) reads its command line: a verb,
 * the words it takes, then for a gesture, the options that say which control and
 * how, as `click option "add total" --starting --with Shift`.
 */

import { resolve } from "node:path";
import type { Scope } from "../../src/drive-gestures.js";
import type { Click, Held } from "./mouse.js";

/** A command line the verbs cannot read, reported apart from a failure inside
 *  the instance. */
export class UsageError extends Error {}

export type Options = Scope & Click;

type Read = (value: string) => Options;

/** The options that take a value, and those that stand alone. */
const VALUED: Readonly<Record<string, Read>> = {
	"--in": (within) => ({ within }),
	"--with": (modifiers) => ({ held: heldThrough(modifiers) }),
	"--times": (times) => ({ times: number(times) }),
};
const ALONE: Readonly<Record<string, Options>> = {
	"--starting": { starting: true },
	"--middle": { button: "middle" },
};

const FINDS = ["--in", "--starting"];

/** How many words each gesture takes, and the options it can follow them with. */
const GESTURES: Readonly<
	Record<string, { words: number; options: readonly string[] }>
> = {
	click: { words: 2, options: [...FINDS, "--with", "--times", "--middle"] },
	hover: { words: 2, options: FINDS },
	context: { words: 2, options: FINDS },
	drag: { words: 4, options: [...FINDS, "--with"] },
	scroll: { words: 4, options: FINDS },
	select: { words: 2, options: ["--in"] },
	type: { words: 3, options: FINDS },
};

export interface CommandLine {
	readonly verb: string | undefined;
	readonly words: readonly string[];
	readonly options: Options;
}

export function parse(args: readonly string[]): CommandLine {
	const [verb, ...rest] = args;
	const gesture =
		verb !== undefined && Object.hasOwn(GESTURES, verb)
			? GESTURES[verb]
			: undefined;
	if (!gesture) return { verb, words: rest, options: {} };

	const words = rest.slice(0, gesture.words);
	const line = {
		verb,
		words,
		options: optionsIn(rest.slice(gesture.words), {
			verb,
			allowed: gesture.options,
		}),
	};
	exactly(line, gesture.words);
	return line;
}

function optionsIn(
	words: readonly string[],
	{ verb, allowed }: { verb: string | undefined; allowed: readonly string[] },
): Options {
	let options: Options = {};
	for (let at = 0; at < words.length; at++) {
		const option = words[at];
		if (!allowed.includes(option)) {
			throw new UsageError(
				`${verb} does not take "${option}" there; quote a name or text that holds spaces, and end with any of ${allowed.join(", ")}`,
			);
		}
		if (Object.hasOwn(ALONE, option)) {
			options = { ...options, ...ALONE[option] };
			continue;
		}

		at++;
		const value = words[at];
		if (value === undefined) throw new UsageError(`${option} takes a value`);
		options = { ...options, ...VALUED[option](value) };
	}
	return options;
}

const MODIFIERS: Readonly<Record<string, keyof Held>> = {
	Meta: "meta",
	Shift: "shift",
	Ctrl: "ctrl",
	Alt: "alt",
};

function heldThrough(modifiers: string): Held {
	return Object.fromEntries(
		modifiers.split("+").map((name) => {
			if (!Object.hasOwn(MODIFIERS, name)) {
				throw new UsageError(`"${name}" is not Meta, Shift, Ctrl or Alt`);
			}
			return [MODIFIERS[name], true];
		}),
	);
}

/** A whole number a word of the command line gives. */
export function number(word: string): number {
	const read = Number(word);
	if (word.trim() === "" || !Number.isInteger(read)) {
		throw new UsageError(`"${word}" is not a whole number`);
	}
	return read;
}

/** Refuses a line whose verb takes `count` words and got another number of
 *  them, so a name or text left unquoted is not cut at its first space. */
export function exactly({ verb, words }: CommandLine, count: number): void {
	if (words.length !== count) {
		throw new UsageError(
			`${verb} takes ${count} arguments and got ${words.length}; quote a name or text that holds spaces`,
		);
	}
}

/** What the name of a repository on another machine starts with. */
const ON_ANOTHER_MACHINE = "tailnet://";

/**
 * The repository a word of the command line names, as the window is given it: a
 * path on this machine made absolute, and the name of one on another machine as
 * it was typed.
 */
export function repository(word: string): string {
	return word.startsWith(ON_ANOTHER_MACHINE) ? word : resolve(word);
}
