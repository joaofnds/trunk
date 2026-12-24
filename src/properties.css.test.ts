import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";

const root = resolve(process.cwd(), "src");
const properties = readFileSync(join(root, "properties.css"), "utf8");
const bundle = JSON.parse(
	readFileSync(resolve(process.cwd(), "src-tauri/tauri.conf.json"), "utf8"),
);

/** Every file that can set or read a property: a component, a stylesheet or a
 *  module, with the registrations themselves left out. */
function sources(dir = root): string[] {
	return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) return sources(full);
		const isSource = /\.(svelte|css|ts)$/.test(entry.name);
		const isExcluded =
			entry.name.endsWith(".test.ts") || entry.name === "properties.css";
		return isSource && !isExcluded ? [readFileSync(full, "utf8")] : [];
	});
}

interface Registration {
	readonly name: string;
	readonly body: string;
}

function registrations(css: string): Registration[] {
	return Array.from(css.matchAll(/@property (--[\w-]+) \{([^}]*)\}/g)).map(
		([, name, body]) => ({ name, body }),
	);
}

describe("properties.css", () => {
	const registered = registrations(properties);
	const names = new Set(registered.map(({ name }) => name));
	const all = sources().join("\n");

	it("registers at least one property", () => {
		expect(registered.length).toBeGreaterThan(0);
	});

	it("is honored on the oldest macOS the app declares, since WebKit before Safari 16.4 (macOS 13.3) drops every registration", () => {
		const [major, minor = 0] = bundle.bundle.macOS.minimumSystemVersion
			.split(".")
			.map(Number);

		expect(major * 100 + minor).toBeGreaterThanOrEqual(13 * 100 + 3);
	});

	it.each(registered)(
		"$name carries a syntax, inherits and an initial value, since a browser drops an incomplete registration without a word",
		({ body }) => {
			expect(body).toMatch(/syntax: "(?:\*|<[a-z-]+>)";/);
			expect(body).toMatch(/inherits: (?:true|false);/);
			expect(body).toMatch(/initial-value: [^;]+;/);
		},
	);

	it.each(registered)(
		"$name is not typed as a length, since WebKit applies the page zoom to a registered length twice",
		({ body }) => {
			expect(body).not.toMatch(/syntax: "<length/);
		},
	);

	it.each(registered)(
		"$name is set by a component or module at runtime, so the registration is not a token in disguise",
		({ name }) => {
			expect(all).toMatch(new RegExp(`${name}(?=["=:])`));
		},
	);

	it.each(registered)("$name is read by a stylesheet", ({ name }) => {
		expect(all).toMatch(new RegExp(`var\\(${name}[,)]`));
	});

	it("holds or a stylesheet declares every property read, since a browser drops a declaration that reads any other without a word", () => {
		const styles = all.replace(/\/\*[\s\S]*?\*\//g, "");
		const declared = new Set(
			Array.from(styles.matchAll(/(?:^|[\s;{"])(--[\w-]+)\s*:/gm)).map(
				([, name]) => name,
			),
		);

		const read = Array.from(styles.matchAll(/var\(\s*(--[\w-]+)\s*[,)]/g)).map(
			([, name]) => name,
		);

		expect(read.length).toBeGreaterThan(0);
		expect(
			read.filter((name) => !declared.has(name) && !names.has(name)),
		).toEqual([]);
	});

	it("registers every property a component hands off through a style:-- directive", () => {
		const handedOff = Array.from(all.matchAll(/style:(--[\w-]+)=/g)).map(
			([, name]) => name,
		);

		const unregistered = Array.from(new Set(handedOff)).filter(
			(name) => !names.has(name),
		);

		expect(unregistered).toEqual([]);
	});
});
