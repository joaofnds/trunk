import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { linkCommitReferences } from "./review-commit-links.svelte.js";

const COMMIT = "abc1234def5678abc1234def5678abc1234def56";

/** The commits a repository holds, which a fetch can add to. */
class KnownCommits {
	#oids = $state.raw<readonly string[]>([COMMIT]);
	readonly visited: string[] = [];

	async resolve(hashes: readonly string[]): Promise<Record<string, string>> {
		const oids = this.#oids;
		return Object.fromEntries(
			hashes.flatMap((hash) =>
				oids.filter((oid) => oid.startsWith(hash)).map((oid) => [hash, oid]),
			),
		);
	}

	navigate(oid: string): void {
		this.visited.push(oid);
	}

	become(...oids: readonly string[]): void {
		this.#oids = oids;
	}
}

class Comment {
	readonly node = document.createElement("div");
	readonly commits = new KnownCommits();
	#detach: (() => void) | undefined;

	constructor(html: string, fullHash?: string) {
		this.node.innerHTML = html;
		document.body.append(this.node);
		const stop = $effect.root(() => {
			this.#detach =
				linkCommitReferences(this.commits, html, fullHash)?.(this.node) ??
				undefined;
		});
		onTestFinished(() => {
			stop();
			this.node.remove();
		});
	}

	get links(): HTMLAnchorElement[] {
		return [
			...this.node.querySelectorAll<HTMLAnchorElement>("a.review-commit-link"),
		];
	}

	get linkedTexts(): (string | null)[] {
		return this.links.map((link) => link.textContent);
	}

	/** Sends the first link an event, and says whether the page's own handling
	 *  of it went ahead. */
	press(type: string): boolean {
		return this.links[0].dispatchEvent(
			new MouseEvent(type, { bubbles: true, cancelable: true }),
		);
	}

	detach(): void {
		this.#detach?.();
	}
}

async function shownComment(html: string, fullHash?: string): Promise<Comment> {
	const comment = new Comment(html, fullHash);
	await setImmediate();
	return comment;
}

describe(linkCommitReferences, () => {
	it("links the hash of a commit the repository holds", async () => {
		const comment = await shownComment("<p>Broken since abc1234, I think</p>");

		expect(comment.linkedTexts).toEqual(["abc1234"]);
		expect(comment.links[0].href).toContain(`#commit-${COMMIT}`);
		expect(comment.node).toHaveTextContent("Broken since abc1234, I think");
	});

	it("links every hash in a line and leaves the unknown ones as text", async () => {
		const comment = await shownComment("ABC1234, then beef, then abc1234d.");

		expect(comment.linkedTexts).toEqual(["ABC1234", "abc1234d"]);
		expect(comment.node).toHaveTextContent(
			"ABC1234, then beef, then abc1234d.",
		);
	});

	it("leaves a hash inside a longer word alone", async () => {
		const comment = await shownComment("xabc1234 abc1234_old");

		expect(comment.links).toEqual([]);
	});

	it("leaves a hash inside another link alone", async () => {
		const comment = await shownComment('<a href="#x">abc1234</a>');

		expect(comment.links).toEqual([]);
	});

	it("resolves a shortened hash by the full one it stands for", async () => {
		const comment = await shownComment("abc1234", COMMIT);

		expect(comment.links[0].title).toContain(COMMIT);
	});

	it("goes to the commit when its link is clicked", async () => {
		const comment = await shownComment("see abc1234");

		const followed = comment.press("click");

		expect(followed).toBe(false);
		expect(comment.commits.visited).toEqual([COMMIT]);
	});

	it("goes nowhere on a middle click, which would open another window", async () => {
		const comment = await shownComment("see abc1234");

		const followed = comment.press("auxclick");

		expect(followed).toBe(false);
		expect(comment.commits.visited).toEqual([]);
	});

	it("puts the text back once the comment is taken down", async () => {
		const comment = await shownComment("see abc1234 again");

		comment.detach();

		expect(comment.links).toEqual([]);
		expect(comment.node.childNodes).toHaveLength(1);
		expect(comment.node).toHaveTextContent("see abc1234 again");
	});

	describe("when the repository changes", () => {
		it("links a hash whose commit a fetch brought", async () => {
			const comment = await shownComment("see feed123");

			comment.commits.become("feed1234567");
			await setImmediate();

			expect(comment.linkedTexts).toEqual(["feed123"]);
		});

		it("unlinks a hash whose commit is gone", async () => {
			const comment = await shownComment("see abc1234 again");

			comment.commits.become();
			await setImmediate();

			expect(comment.links).toEqual([]);
			expect(comment.node).toHaveTextContent("see abc1234 again");
		});

		it("keeps a link that still leads to the same commit, with the focus on it", async () => {
			const comment = await shownComment("see abc1234");
			comment.links[0].focus();

			comment.commits.become(COMMIT, "feed1234567");
			await setImmediate();

			expect(document.activeElement).toBe(comment.links[0]);
		});
	});

	describe("while the reader selects the comment's text", () => {
		it("links nothing until the selection ends", async () => {
			const comment = new Comment("see abc1234");
			document.getSelection()?.selectAllChildren(document.body);
			await setImmediate();
			const whileSelected = comment.linkedTexts;

			document.getSelection()?.removeAllRanges();
			document.dispatchEvent(new Event("selectionchange"));

			expect(whileSelected).toEqual([]);
			expect(comment.linkedTexts).toEqual(["abc1234"]);
		});
	});

	describe("on a right click", () => {
		let host: RepositoryReadHost;
		beforeEach(() => {
			host = RepositoryReadHost.untilTestEnds();
		});

		it("offers to copy the commit's whole hash", async () => {
			const comment = await shownComment("see abc1234");

			comment.press("contextmenu");
			await vi.waitFor(() => host.contextMenu.choose("Copy SHA"));

			await vi.waitFor(() => expect(host.clipboard.text).toBe(COMMIT));
		});
	});
});
