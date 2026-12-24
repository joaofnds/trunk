import { setImmediate } from "node:timers/promises";
import { onTestFinished } from "vitest";
import { linkCommitReferences } from "../../lib/review/review-commit-links.svelte.js";
import { KnownCommits } from "./known-commits.svelte.js";

export const KNOWN_COMMIT = "abc1234def5678abc1234def5678abc1234def56";

/** A comment on the page of a repository that holds `KNOWN_COMMIT`, with the commits it
 *  names linked. */
export class LinkedComment {
	readonly node = document.createElement("div");
	readonly commits = new KnownCommits(KNOWN_COMMIT);
	#detach: (() => void) | undefined;

	/** A comment whose commits the repository has had time to look up. */
	static async shown(html: string, fullHash?: string): Promise<LinkedComment> {
		const comment = new LinkedComment(html, fullHash);
		await setImmediate();
		return comment;
	}

	constructor(html: string, fullHash?: string) {
		this.node.innerHTML = html;
		document.body.append(this.node);
		const stop = $effect.root(() => {
			this.#detach =
				linkCommitReferences(this.commits, { source: html, fullHash })?.(
					this.node,
				) ?? undefined;
		});
		onTestFinished(() => {
			stop();
			this.node.remove();
		});
	}

	get links(): HTMLAnchorElement[] {
		return Array.from(
			this.node.querySelectorAll<HTMLAnchorElement>("a.review-commit-link"),
		);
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
