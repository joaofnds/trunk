import { describe, expect, it } from "vitest";
import { machineOf, repositoryName, writtenFrom } from "./path.js";

describe("machineOf", () => {
	it.each([
		["tailnet://delta/Users/ada/code/atlas", "delta"],
		["/Users/ada/code/atlas", null],
		["tailnet:///Users/ada/code/atlas", null],
	])("reads the machine of %s as %s", (path, machine) => {
		expect(machineOf(path)).toBe(machine);
	});
});

describe("repositoryName", () => {
	it.each([
		["/Users/test/code/trunk", "trunk"],
		["/Users/test/code/trunk/", "trunk"],
		["C:\\projects\\trunk\\", "trunk"],
		["\\\\server\\team\\trunk", "trunk"],
		["/projects/back\\slash", "back\\slash"],
		["/", "/"],
		["tailnet://delta/Users/ada/code/atlas", "atlas on delta"],
		["tailnet:///Users/ada/code/atlas", "atlas"],
	])("names %s as %s", (path, name) => {
		expect(repositoryName(path)).toBe(name);
	});
});

describe("writtenFrom", () => {
	it.each([
		["/Users/test", "/Users/test", "~/"],
		["/Users/test", "/Users/test/code/trunk", "~/code/trunk"],
		["/Users/test", "/Users/test-tools/code", "/Users/test-tools/code"],
		["C:\\Users\\test\\", "C:\\Users\\test\\code\\trunk", "~\\code\\trunk"],
		["\\\\home\\team", "\\\\home\\team\\trunk", "~\\trunk"],
		[
			"C:\\Users\\test",
			"C:\\Users\\test-tools\\code",
			"C:\\Users\\test-tools\\code",
		],
		["", "/Users/test/code/trunk", "/Users/test/code/trunk"],
	])("from the home %j writes %s as %s", (home, path, written) => {
		expect(writtenFrom({ home, path })).toBe(written);
	});
});
