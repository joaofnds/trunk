import { resolve } from "node:path";
import type { Scope } from "../../src/drive-gestures.js";
import { itemAt } from "../../src/lib/item-at.js";
import type { Click, Held } from "./mouse.js";

export class UsageError extends Error {}

export type Options = Scope & Click;

interface Option {
	readonly takesValue: boolean;
	readonly read: (value: string) => Options;
}

const OPTIONS: ReadonlyMap<string, Option> = new Map<string, Option>([
	["--in", { takesValue: true, read: (within) => ({ within }) }],
	[
		"--with",
		{
			takesValue: true,
			read: (modifiers) => ({ held: heldThrough(modifiers) }),
		},
	],
	[
		"--times",
		{ takesValue: true, read: (times) => ({ times: number(times) }) },
	],
	["--starting", { takesValue: false, read: () => ({ starting: true }) }],
	["--middle", { takesValue: false, read: () => ({ button: "middle" }) }],
]);

const FINDS = ["--in", "--starting"];

interface Gesture {
	readonly words: number;
	readonly options: readonly string[];
}

const GESTURES: ReadonlyMap<string, Gesture> = new Map<string, Gesture>([
	["click", { words: 2, options: [...FINDS, "--with", "--times", "--middle"] }],
	["hover", { words: 2, options: FINDS }],
	["context", { words: 2, options: FINDS }],
	["drag", { words: 4, options: [...FINDS, "--with"] }],
	["scroll", { words: 4, options: FINDS }],
	["select", { words: 2, options: ["--in"] }],
	["type", { words: 3, options: FINDS }],
]);

export interface CommandLine {
	readonly verb: string | undefined;
	readonly words: readonly string[];
	readonly options: Options;
}

export function parse(args: readonly string[]): CommandLine {
	const [verb, ...rest] = args;
	const gesture = verb === undefined ? undefined : GESTURES.get(verb);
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
		const word = itemAt(words, at);
		const option = allowed.includes(word) ? OPTIONS.get(word) : undefined;
		if (!option) {
			throw new UsageError(
				`${verb} does not take "${word}" there; quote a name or text that holds spaces, and end with any of ${allowed.join(", ")}`,
			);
		}

		if (option.takesValue) at++;
		const value = words[at];
		if (value === undefined) throw new UsageError(`${word} takes a value`);

		options = { ...options, ...option.read(value) };
	}

	return options;
}

const MODIFIERS: ReadonlyMap<string, keyof Held> = new Map<string, keyof Held>([
	["Meta", "meta"],
	["Shift", "shift"],
	["Ctrl", "ctrl"],
	["Alt", "alt"],
]);

function heldThrough(modifiers: string): Held {
	return Object.fromEntries(
		modifiers.split("+").map((name) => {
			const modifier = MODIFIERS.get(name);
			if (modifier === undefined) {
				throw new UsageError(`"${name}" is not Meta, Shift, Ctrl or Alt`);
			}

			return [modifier, true];
		}),
	);
}

export function number(word: string): number {
	const read = Number(word);
	if (word.trim() === "" || !Number.isInteger(read)) {
		throw new UsageError(`"${word}" is not a whole number`);
	}

	return read;
}

export function exactly({ verb, words }: CommandLine, count: number): void {
	if (words.length !== count) {
		throw new UsageError(
			`${verb} takes ${count} arguments and got ${words.length}; quote a name or text that holds spaces`,
		);
	}
}

const ON_ANOTHER_MACHINE = "tailnet://";

export function repository(word: string): string {
	return word.startsWith(ON_ANOTHER_MACHINE) ? word : resolve(word);
}
