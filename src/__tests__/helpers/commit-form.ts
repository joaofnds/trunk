import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitForm from "../../components/staging/CommitForm.svelte";
import type { HeadCommitMessage } from "../../lib/command-replies.js";
import { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

export const SUMMARY = "Summary (required)";
export const DESCRIPTION = "Description (optional)";

export function commitFormHost(): RepositoryReadHost {
	const host = RepositoryReadHost.untilTestEnds();
	host.accepts("create_commit", "amend_commit", "stash_save");
	host.seedResponse("get_head_commit_message", headCommit());
	return host;
}

export function headCommit(
	overrides: Partial<HeadCommitMessage> = {},
): HeadCommitMessage {
	return {
		oid: "head-1",
		subject: "Prev subject",
		body: "Prev body",
		...overrides,
	};
}

export function drafted(subject: string, body = ""): CommitFormSession {
	const session = new CommitFormSession();
	session.draft = { subject, body };
	return session;
}

export async function showCommitForm(
	props: Partial<ComponentProps<typeof CommitForm>> = {},
	context = new Map<symbol, unknown>(),
) {
	const form = render(CommitForm, {
		props: {
			repoPath: "/repo",
			stagedCount: 1,
			showStagedCount: false,
			session: new CommitFormSession(),
			ondraftsummaryfocuschange: () => {},
			...props,
		},
		context,
	});
	await repliesShown();
	return form;
}

export async function openTab(name: string): Promise<void> {
	await fireEvent.click(screen.getByRole("tab", { name }));
	await repliesShown();
}

export async function write(field: string, text: string): Promise<void> {
	await fireEvent.input(screen.getByPlaceholderText(field), {
		target: { value: text },
	});
}

/** Presses Enter in `field`, and says whether the field may take the
 *  key as typing. */
export async function pressEnterIn(
	field: string,
	keys: KeyboardEventInit = {},
): Promise<boolean> {
	const typed = await fireEvent.keyDown(screen.getByPlaceholderText(field), {
		key: "Enter",
		...keys,
	});
	await repliesShown();
	return typed;
}

export function formShown() {
	return {
		tab: selectedTab(),
		summary: summaryField().value,
		...description(),
	};
}

export function summaryField(): HTMLInputElement {
	return screen.getByTestId<HTMLInputElement>("commit-form-subject");
}

function selectedTab(): string | undefined {
	return screen.getByRole("tab", { selected: true }).textContent?.trim();
}

function description(): { description?: string } {
	const field = screen.queryByPlaceholderText<HTMLTextAreaElement>(DESCRIPTION);
	return field ? { description: field.value } : {};
}

export function submitButton(): HTMLElement {
	return screen.getByTestId("commit-form-submit");
}
