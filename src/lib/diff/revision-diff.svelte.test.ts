import { describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { listedFile } from "../../__tests__/helpers/listed-file.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import type { FileDiff } from "../command-replies.js";
import { displayPath, pathKey } from "../files/file-status.js";
import { RevisionDiff } from "./revision-diff.svelte.js";

const hunk = { contextLines: 3, ignoreWhitespace: false, showFullFile: false };
const full = { ...hunk, showFullFile: true };
const head = {
	repository: () => "/repo",
	source: () => "head",
	files: () => [],
	options: () => hunk,
};
const slot = { source: "head", path: pathKey("app.ts") };

describe(RevisionDiff, () => {
	it("names the open file as the list does before its diff arrives", () => {
		const entry = listedFile(displayPath(slot.path));
		const diff = new RevisionDiff({
			...head,
			files: () => [listedFile("readme.md"), entry],
			read: () => new Promise(() => {}),
		});

		void diff.reload(slot.path);

		expect({ file: diff.file, listed: diff.listed }).toEqual({
			file: null,
			listed: entry,
		});
	});

	it("shows no diff that was read for another revision", () => {
		let oid = "head";
		const diff = new RevisionDiff({
			...head,
			source: () => oid,
			read: () => new Promise(() => {}),
		});
		diff.show(slot, {
			diff: changedFile([], displayPath(slot.path)),
			options: hunk,
		});

		oid = "second";

		expect(diff.file).toBeNull();
	});

	it("keeps the mode of a read that found no diff", async () => {
		const diff = new RevisionDiff({
			...head,
			files: () => [listedFile(displayPath(slot.path))],
			options: () => full,
			read: async () => null,
		});

		await diff.reload(slot.path);

		expect({ file: diff.file, mode: diff.mode }).toEqual({
			file: null,
			mode: "full",
		});
	});

	it("reads the full file for a comment without replacing the shown hunk", async () => {
		const file = changedFile([], displayPath(slot.path));
		const content = { ...file, new_id: anObjectId("blob") };
		const requests: boolean[] = [];
		const diff = new RevisionDiff({
			...head,
			read: async ({ options }) => {
				requests.push(options.showFullFile);

				return content;
			},
		});
		diff.show(slot, { diff: file, options: hunk });

		const comment = await diff.fullFile(slot.path);

		expect(comment).toEqual(content);
		expect(diff.file).toEqual(file);
		expect(diff.mode).toBe("hunk");
		expect(requests).toEqual([true]);
	});

	it("keeps the newer mode and content when the older read finishes last", async () => {
		const first = Promise.withResolvers<FileDiff | null>();
		const current = { ...changedFile([], "app.ts"), new_size: 42 };
		let reply = first.promise;
		let options = hunk;
		const diff = new RevisionDiff({
			...head,
			options: () => options,
			read: () => reply,
		});
		const older = diff.reload(pathKey("app.ts"));

		reply = Promise.resolve(current);
		options = full;
		await diff.reload(pathKey("app.ts"));
		first.resolve(changedFile([], "app.ts"));
		await older;

		expect(diff.mode).toBe("full");
		expect(diff.file).toEqual(current);
	});

	it("keeps a reopened file loading when its first read fails", async () => {
		const first = Promise.withResolvers<FileDiff | null>();
		const latest = Promise.withResolvers<FileDiff | null>();
		let reply = first.promise;
		const errors: unknown[] = [];
		const diff = new RevisionDiff({
			...head,
			read: () => reply,
			onError: (error) => errors.push(error),
		});
		const stale = diff.reload(pathKey("app.ts"));
		diff.close();
		reply = latest.promise;
		const reopened = diff.reload(pathKey("app.ts"));

		first.reject(new Error("first read failed"));
		await stale;
		const whileLoading = { loading: diff.loading, error: diff.error };
		latest.resolve(null);
		await reopened;

		expect(whileLoading).toEqual({ loading: true, error: null });
		expect(errors).toEqual([]);
	});

	it("discards a failed read after the revision changes", async () => {
		const reply = Promise.withResolvers<FileDiff | null>();
		let oid = "first";
		const diff = new RevisionDiff({
			...head,
			source: () => oid,
			read: () => reply.promise,
		});
		const first = diff.reload(pathKey("app.ts"));

		oid = "second";
		reply.reject(new Error("first failed"));
		await first;

		expect(diff.error).toBeNull();
	});

	it("abandons a comment's full-file read when its file closes", async () => {
		const fullFile = Promise.withResolvers<FileDiff | null>();
		const diff = new RevisionDiff({ ...head, read: () => fullFile.promise });
		diff.show(slot, {
			diff: changedFile([], displayPath(slot.path)),
			options: hunk,
		});
		const comment = diff.fullFile(slot.path);

		diff.close();
		fullFile.resolve(changedFile([], displayPath(slot.path)));

		expect(await comment).toBeNull();
	});

	it("keeps a reused diff visible when the intervening read fails", async () => {
		const pending = Promise.withResolvers<FileDiff | null>();
		const file = changedFile([], displayPath(slot.path));
		const diff = new RevisionDiff({ ...head, read: () => pending.promise });
		diff.show(slot, { diff: file, options: hunk });
		const other = diff.reload(pathKey("readme.md"));

		diff.reuse(slot.path);
		pending.reject(new Error("readme failed"));
		await other;

		expect(diff.file).toEqual(file);
		expect(diff.error).toBeNull();
		expect(diff.loading).toBe(false);
	});
});
