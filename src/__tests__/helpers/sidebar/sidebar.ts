import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { RefsResponse } from "../../../lib/command-replies.js";
import { clockContext } from "../clock-context.js";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { aRemoteName } from "../git-names.js";
import { press } from "../press-button.js";
import { idleRemote } from "../remote-state.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import SidebarOnRefs from "./sidebar-on-refs.svelte";

type SidebarProps = ComponentProps<typeof SidebarOnRefs>;

interface SidebarOptions {
	readonly refs: Partial<RefsResponse>;
	readonly props?: Partial<Omit<SidebarProps, "changes">>;
	readonly changes?: FakeRepositoryChanges;
	readonly scheduler?: FakeScheduler;
}

/** The sidebar of the repository at `/test/repo`. */
export class Sidebar {
	private constructor(
		readonly changes: FakeRepositoryChanges,
		private readonly host: RepositoryReadHost,
		private readonly view: ReturnType<typeof render>,
	) {}

	static show(
		host: RepositoryReadHost,
		{
			refs,
			props,
			changes = new FakeRepositoryChanges(),
			scheduler,
		}: SidebarOptions,
	): Sidebar {
		host.seedResponse("list_refs", refsOf(refs));
		host.seedResponse("list_remotes", [aRemoteName("origin")]);

		return new Sidebar(
			changes,
			host,
			render(SidebarOnRefs, {
				props: { ...idleProps(), ...props, changes },
				context: clockContext(scheduler),
			}),
		);
	}

	async update(props: Partial<SidebarProps>): Promise<void> {
		await this.view.rerender(props);
	}

	close(): void {
		this.view.unmount();
	}

	async pressSection(heading: string): Promise<void> {
		await fireEvent.click(await screen.findByText(heading));
	}

	get filter(): HTMLElement {
		return screen.getByRole("textbox", {
			name: "Filter branches, tags, stashes",
		});
	}

	async search(text: string): Promise<void> {
		await fireEvent.input(this.filter, { target: { value: text } });
	}

	/** Every row drawn as `name`, which two remote branches may share. */
	rows(name: string): HTMLElement[] {
		return screen.getAllByRole("button", { name });
	}

	async doubleClick(name: string): Promise<void> {
		await fireEvent.dblClick(await screen.findByText(name));
	}

	/** Opens the form for a new branch, types its name and returns the field. */
	async nameBranch(name: string): Promise<HTMLElement> {
		await this.press("Create new branch");
		await fireEvent.input(this.newBranchName(), { target: { value: name } });

		return this.newBranchName();
	}

	async createBranch(name: string): Promise<void> {
		await this.nameBranch(name);
		await press("Create");
	}

	/** Opens the form for a new stash, types its name and returns the field. */
	async nameStash(name: string): Promise<HTMLElement> {
		await this.press("Create new stash");
		await fireEvent.input(this.newStashName(), { target: { value: name } });

		return this.newStashName();
	}

	/** Answers the form that a branch's Rename opens. */
	async renameTo(name: string): Promise<void> {
		await fireEvent.input(await screen.findByLabelText(/^New name/), {
			target: { value: name },
		});
		await press("Rename branch");
	}

	newBranchName(): HTMLElement {
		return screen.getByRole("textbox", { name: "New branch name" });
	}

	newStashName(): HTMLElement {
		return screen.getByRole("textbox", { name: "Stash name" });
	}

	async press(label: string): Promise<void> {
		await fireEvent.click(await screen.findByLabelText(label));
	}

	/** What the menu of `row` offers. */
	async menuOf(row: HTMLElement): Promise<(string | undefined)[]> {
		const menu = this.host.contextMenu;
		const before = menu.openedCount;
		await fireEvent.contextMenu(row);
		await waitFor(() => {
			if (menu.openedCount === before) throw new Error("No menu opened");
		});

		return menu.items().map(({ label }) => label);
	}

	async choose(item: string, name: string): Promise<void> {
		await this.menuOf(await screen.findByText(name));
		this.host.contextMenu.choose(item);
	}
}

export function refsOf(refs: Partial<RefsResponse>): RefsResponse {
	return { local: [], remote: [], tags: [], stashes: [], ...refs };
}

function idleProps(): Omit<SidebarProps, "changes"> {
	return {
		repoPath: "/test/repo",
		remoteState: idleRemote(),
		loadedRows: 0,
		onlaidout: () => {},
		onhiddenknown: () => {},
		onrefnavigate: () => {},
		workingTreeDirty: false,
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
	};
}
