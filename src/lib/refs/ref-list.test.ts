import { describe, expect, it } from "vitest";
import {
	makeBranch,
	makeRef,
	makeRemoteBranch,
	makeStash,
} from "../../__tests__/helpers/factories.js";
import { refsOf } from "../../__tests__/helpers/sidebar/sidebar.js";
import { refListOf } from "./ref-list.js";

describe(refListOf, () => {
	it("orders local branches by name, whatever the case of their first letter", () => {
		const refs = refListOf(
			refsOf({
				local: [makeBranch("topic"), makeBranch("Docs"), makeBranch("main")],
			}),
		);

		expect(refs.local.map(({ shown }) => shown)).toEqual([
			"Docs",
			"main",
			"topic",
		]);
	});

	it("orders remote branches by name", () => {
		const refs = refListOf(
			refsOf({
				remote: [
					makeRemoteBranch("origin", "topic"),
					makeRemoteBranch("origin", "main"),
				],
			}),
		);

		expect(refs.remote.map(({ nameInRemote }) => nameInRemote)).toEqual([
			"main",
			"topic",
		]);
	});

	it("orders tags by the numbers in them", () => {
		const refs = refListOf(
			refsOf({
				tags: ["v1.10.0", "v1.9.0"].map((name) =>
					makeRef({ short_name: name, ref_type: "Tag" }),
				),
			}),
		);

		expect(refs.tags.map(({ shown }) => shown)).toEqual(["v1.9.0", "v1.10.0"]);
	});

	it("keeps the stashes as git stacks them", () => {
		const stashes = [
			makeStash(0, { name: "zoom" }),
			makeStash(1, { name: "align" }),
		];

		expect(refListOf(refsOf({ stashes })).stashes).toEqual(stashes);
	});
});
