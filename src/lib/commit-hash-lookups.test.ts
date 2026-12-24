import { describe, expect, it } from "vitest";
import { CommitHashLookups } from "./commit-hash-lookups.js";

describe(CommitHashLookups, () => {
	class RecordedLookups {
		readonly asked: (readonly string[])[] = [];
		failing = false;

		readonly lookup = async (hashes: readonly string[]) => {
			this.asked.push(hashes);
			if (this.failing) throw new Error("repository busy");

			return Object.fromEntries(hashes.map((hash) => [hash, `${hash}-full`]));
		};
	}

	it("asks once for the hashes of comments that appear together", async () => {
		const lookups = new RecordedLookups();
		const commits = new CommitHashLookups(lookups.lookup);

		const answers = await Promise.all([
			commits.resolve(["a", "b"]),
			commits.resolve(["b", "c"]),
		]);

		expect(lookups.asked).toEqual([["a", "b", "c"]]);
		expect(answers).toEqual([
			{ a: "a-full", b: "b-full" },
			{ b: "b-full", c: "c-full" },
		]);
	});

	it("asks no more than 128 hashes at a time", async () => {
		const lookups = new RecordedLookups();
		const commits = new CommitHashLookups(lookups.lookup);

		await commits.resolve(Array.from({ length: 130 }, (_, i) => `hash${i}`));

		expect(lookups.asked.map((hashes) => hashes.length)).toEqual([128, 2]);
	});

	it("answers a hash it knows without asking again", async () => {
		const lookups = new RecordedLookups();
		const commits = new CommitHashLookups(lookups.lookup);
		await commits.resolve(["a"]);

		await commits.resolve(["a"]);

		expect(lookups.asked).toEqual([["a"]]);
	});

	it("asks again for a hash whose lookup failed", async () => {
		const lookups = new RecordedLookups();
		const commits = new CommitHashLookups(lookups.lookup);
		lookups.failing = true;
		await expect(commits.resolve(["a"])).rejects.toThrow("repository busy");

		lookups.failing = false;

		await expect(commits.resolve(["a"])).resolves.toEqual({ a: "a-full" });
	});
});
