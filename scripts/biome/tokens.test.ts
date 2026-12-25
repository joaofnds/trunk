import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const PLUGINS = ["color", "type", "length"] as const;

/** Every off-token declaration in a fixture opens a `.bad { prop:` line of its
 *  own. */
const isBadDeclaration = (text: string) => /^\.bad \{ [a-z-]+:/.test(text);

describe.each(PLUGINS)("tokens-%s.grit", (plugin) => {
	const plugins = [`tokens-${plugin}`];

	it("flags every declaration in its bad fixture as an error", () => {
		const bad = fixture(`${plugin}-bad.css`);

		expect(lint(plugins, bad)).toEqual(errorsWhere(bad, isBadDeclaration));
	});

	it("passes its good fixture", () => {
		expect(lint(plugins, fixture(`${plugin}-good.css`))).toEqual([]);
	});

	it("passes the token sheet itself", () => {
		expect(lint(plugins, resolve(process.cwd(), "src/tokens.css"))).toEqual([]);
	});
});

describe("inside a component's <style> block", () => {
	it("flags the off-token declarations and nothing in the compliant rule", () => {
		const component = fixture("scoped.svelte.txt");

		expect(
			lint(
				PLUGINS.map((plugin) => `tokens-${plugin}`),
				component,
			),
		).toEqual(errorsWhere(component, isBadDeclaration));
	});
});
