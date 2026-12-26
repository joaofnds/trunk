import { itemAt } from "../../src/lib/item-at.js";
import { withoutComments } from "../source-text.js";
import { faded, mixed, type Oklch } from "./oklch.js";
import { listed } from "./stylesheet.js";

const DECLARATION = /(--[\w-]+)\s*:\s*([^;]+);/g;
const CALL = /^([\w-]+)\((.*)\)$/s;
const COLOR = /^([\d.]+) ([\d.]+) ([\d.]+)(?: \/ ([\d.]+))?$/;
const READ = /^var\((--[\w-]+)\)$/;
const SHARE = /^(.*\S)\s+([\d.]+)%$/s;

/** Works out the colors a stylesheet's tokens stand for. */
export class Palette {
	private readonly tokens: ReadonlyMap<string, string>;

	constructor(css: string) {
		this.tokens = new Map(
			Array.from(
				withoutComments(css).matchAll(DECLARATION),
				(declaration): [string, string] => [
					itemAt(declaration, 1),
					itemAt(declaration, 2).trim(),
				],
			),
		);
	}

	/** `expression` is a token's name or any color the tokens are written in. */
	color(expression: string): Oklch {
		if (expression.startsWith("--")) {
			return this.color(this.valueOf(expression));
		}

		const call = CALL.exec(expression);
		if (!call) throw unresolved(expression);

		const content = itemAt(call, 2);
		switch (call[1]) {
			case "var":
				return this.color(content);
			case "oklch":
				return stated(content);
			case "color-mix":
				return this.mix(content);
			default:
				throw unresolved(expression);
		}
	}

	/** `expression` is a token's name or the `var()` that reads it. */
	number(expression: string): number {
		const token = READ.exec(expression)?.[1] ?? expression;
		const value = Number(this.valueOf(token));
		if (Number.isNaN(value)) throw new Error(`${token} is not a number`);

		return value;
	}

	private valueOf(token: string): string {
		const value = this.tokens.get(token);
		if (value === undefined) throw new Error(`${token} is not declared`);

		return value;
	}

	private mix(content: string): Oklch {
		const [space, share = "", other = ""] = listed(content);
		const weighted = SHARE.exec(share);
		if (space !== "in oklch" || !weighted) {
			throw unresolved(`color-mix(${content})`);
		}

		const color = this.color(itemAt(weighted, 1));
		const fraction = Number(weighted[2]) / 100;
		if (other === "transparent") return faded(color, fraction);

		const second = this.color(other);
		if (color.alpha < 1 || second.alpha < 1) {
			throw unresolved(`color-mix(${content})`);
		}

		return mixed(color, second, fraction);
	}
}

function stated(content: string): Oklch {
	const numbers = COLOR.exec(content);
	if (!numbers) throw unresolved(`oklch(${content})`);

	const [, lightness, chroma, hue, alpha] = numbers;
	return {
		lightness: Number(lightness),
		chroma: Number(chroma),
		hue: Number(hue),
		alpha: Number(alpha ?? 1),
	};
}

function unresolved(expression: string): Error {
	return new Error(`cannot work out ${expression}`);
}
