import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { firstMatching, openContextMenu, typeInto } from "./dom.js";

const BRANCH_ROW = '[data-testid="branch-row"]';
const ROW_BUTTON = "button";
const CREATE_BUTTON = '[aria-label="Create new branch"]';
const CREATE_INPUT = '[data-testid="branch-create-input"]';
const ROW_VISIBILITY = '[data-testid="branch-row-visibility-btn"]';
const SECTION_VISIBILITY = '[data-testid="branch-section-visibility-btn"]';
const REMOTE_SECTION = '[data-testid="branch-section-remote"]';
const FILTER = 'input[aria-label="Filter branches, tags, stashes"]';

export class BranchesDriver {
	constructor(private readonly menu: FakeMenu) {}

	async contextMenu(name: string): Promise<void> {
		const row = await waitFor(`the ${name} branch row`, () => branchRow(name));
		const target = row.querySelector(ROW_BUTTON);
		if (!target) throw new Error(`the ${name} branch row offers no control`);

		await openContextMenu(target, this.menu, name);
	}

	async create(name: string): Promise<void> {
		const plus = await waitFor("the create-branch button", () =>
			document.querySelector<HTMLButtonElement>(CREATE_BUTTON),
		);
		plus.click();

		const input = await waitFor("the create-branch input", () =>
			document.querySelector<HTMLInputElement>(CREATE_INPUT),
		);
		typeInto(input, name);
		input.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
		);
	}

	async filter(text: string): Promise<void> {
		const field = await waitFor("the branch filter", () =>
			document.querySelector<HTMLInputElement>(FILTER),
		);
		typeInto(field, text);
	}

	filterText(): string | null {
		const field = document.querySelector<HTMLInputElement>(FILTER);
		if (!field || field.closest("[hidden]")) return null;

		return field.value;
	}

	lists(name: string): boolean {
		return branchRow(name) !== null;
	}

	async checkout(name: string): Promise<void> {
		const row = await waitFor(`the ${name} branch row`, () => branchRow(name));
		const target = row.querySelector(ROW_BUTTON);

		target?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
	}

	async checkoutRemote(name: string): Promise<void> {
		const header = await waitFor("the Remote section header", () =>
			document.querySelector<HTMLElement>(
				`${REMOTE_SECTION} [data-testid="branch-section-header"]`,
			),
		);
		header.click();
		const row = await waitFor(`the remote ${name} row`, () =>
			firstMatching(`${REMOTE_SECTION} ${BRANCH_ROW}`, (text) =>
				text.startsWith(name),
			),
		);
		row
			.querySelector(ROW_BUTTON)
			?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
	}

	headBranch(): string | null {
		const row = firstMatching(BRANCH_ROW, (text) => text.endsWith("HEAD"));

		return row?.textContent?.trim().split(/\s/)[0] ?? null;
	}

	refusal(name: string): string | null {
		const banner = branchRow(name)?.querySelector(".error-banner");
		return banner?.textContent?.trim() ?? null;
	}

	async toggleVisibility(name: string): Promise<void> {
		const row = await waitFor(`the ${name} branch row`, () => branchRow(name));
		const eye = await waitFor(`the eye on ${name}`, () =>
			row.querySelector<HTMLButtonElement>(ROW_VISIBILITY),
		);
		eye.click();
	}

	isHidden(name: string): boolean {
		return branchRow(name)?.dataset.hidden === "true";
	}

	offersVisibilityToggle(name: string): boolean {
		return branchRow(name)?.querySelector(ROW_VISIBILITY) != null;
	}

	async toggleSectionVisibility(label: string): Promise<void> {
		const button = await waitFor(`the eye on the ${label} section`, () => {
			const buttons =
				document.querySelectorAll<HTMLButtonElement>(SECTION_VISIBILITY);

			return (
				Array.from(buttons).find((b) =>
					b.getAttribute("aria-label")?.includes(`all ${label} refs`),
				) ?? null
			);
		});
		button.click();
	}
}

function branchRow(name: string): HTMLElement | null {
	return firstMatching(BRANCH_ROW, (text) => text.startsWith(name));
}
