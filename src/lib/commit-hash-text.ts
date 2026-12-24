import type { ResolvedHashes } from "./commit-hash-lookups.js";

const COMMIT_HASH = /(?<!\w)[a-f\d]{4,40}(?!\w)/gi;

/** Whether a text could name a commit, which spares the rest a search. */
export function mayNameCommit(text: string): boolean {
	return /[a-f\d]{4}/i.test(text);
}

interface HashReference {
	readonly label: string;
	readonly index: number;
	readonly hash: string;
}

/** The commit hashes written in an element's text, drawn as links once their
 *  commits are known. */
export class CommitHashText {
	readonly #texts: readonly HashedText[];
	readonly #commits = new WeakMap<Element, string>();
	#shown: ResolvedHashes = {};

	/** `fullHash` is the commit every hash in the element stands for, where the
	 *  element shows it shortened. */
	constructor(
		private readonly element: HTMLElement,
		fullHash: string | undefined,
	) {
		this.#texts = hashedTexts(element, { fullHash });
	}

	get hashes(): string[] {
		return Array.from(new Set(this.#texts.flatMap((text) => text.hashes)));
	}

	/** Links each hash to its commit and unlinks the ones without one. A link
	 *  that still leads to the same commit stays the same element, so it keeps
	 *  the focus. */
	show(resolved: ResolvedHashes): void {
		for (const text of this.#texts) {
			if (!this.element.contains(text.node)) continue;
			if (text.hashes.every((hash) => this.#shown[hash] === resolved[hash])) {
				continue;
			}

			for (const [link, oid] of text.link(resolved)) {
				this.#commits.set(link, oid);
			}
		}
		this.#shown = resolved;
	}

	/** The commit a link made here leads to. */
	commitOf(link: Element): string | undefined {
		return this.#commits.get(link);
	}

	restore(): void {
		for (const text of this.#texts) text.restore();
	}
}

/** One piece of text with hashes in it. Its node keeps what follows the last
 *  link, and the links and the text between them go before it. */
class HashedText {
	readonly hashes: readonly string[];
	readonly #original: string;
	#inserted: readonly ChildNode[] = [];

	constructor(
		readonly node: Text,
		private readonly references: readonly HashReference[],
	) {
		this.hashes = references.map(({ hash }) => hash);
		this.#original = node.data;
	}

	link(resolved: ResolvedHashes): ReadonlyMap<HTMLAnchorElement, string> {
		this.restore();

		const links = new Map<HTMLAnchorElement, string>();
		const before = document.createDocumentFragment();
		let end = 0;
		for (const { label, index, hash } of this.references) {
			const oid = resolved[hash];
			if (!oid) continue;

			const link = commitLink({ label, oid });
			links.set(link, oid);
			before.append(this.#original.slice(end, index), link);
			end = index + label.length;
		}
		if (links.size === 0) return links;

		this.#inserted = Array.from(before.childNodes);
		this.node.data = this.#original.slice(end);
		this.node.before(before);
		return links;
	}

	restore(): void {
		if (this.#inserted.length === 0) return;

		for (const part of this.#inserted) part.remove();
		this.#inserted = [];
		this.node.data = this.#original;
	}
}

function hashedTexts(
	element: HTMLElement,
	{ fullHash }: { readonly fullHash: string | undefined },
): HashedText[] {
	const texts: HashedText[] = [];
	const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
	for (let node = walker.nextNode(); node; node = walker.nextNode()) {
		if (!(node instanceof Text) || node.parentElement?.closest("a")) continue;

		const references = hashesIn(node.data, { fullHash });
		if (references.length > 0) texts.push(new HashedText(node, references));
	}
	return texts;
}

function hashesIn(
	text: string,
	{ fullHash }: { readonly fullHash: string | undefined },
): HashReference[] {
	return Array.from(text.matchAll(COMMIT_HASH), (match) => ({
		label: match[0],
		index: match.index,
		hash: (fullHash ?? match[0]).toLowerCase(),
	}));
}

function commitLink({
	label,
	oid,
}: {
	readonly label: string;
	readonly oid: string;
}): HTMLAnchorElement {
	const link = document.createElement("a");
	link.href = `#commit-${oid}`;
	link.dir = "ltr";
	link.className = "review-commit-link";
	link.title = `Go to commit ${oid} (right-click to copy SHA)`;
	link.textContent = label;
	return link;
}
