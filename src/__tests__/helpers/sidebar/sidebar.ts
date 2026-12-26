import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { RefsResponse } from "../../../lib/command-replies.js";
import { clockContext } from "../clock-context.js";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { aRemoteName } from "../git-names.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import SidebarOnRefs from "./sidebar-on-refs.svelte";
import { sidebarOf } from "./sidebar-props.js";

interface SidebarOptions {
	readonly refs: Partial<RefsResponse>;
	readonly props?: Partial<
		Omit<ComponentProps<typeof SidebarOnRefs>, "changes">
	>;
	readonly changes?: FakeRepositoryChanges;
	readonly scheduler?: FakeScheduler;
}

export class Sidebar {
	readonly changes: FakeRepositoryChanges;
	readonly #host: RepositoryReadHost;
	readonly #view: ReturnType<typeof render>;

	constructor(
		host: RepositoryReadHost,
		{
			refs,
			props,
			changes = new FakeRepositoryChanges(),
			scheduler,
		}: SidebarOptions,
	) {
		this.changes = changes;
		this.#host = host;
		host.seedResponse("list_refs", {
			local: [],
			remote: [],
			tags: [],
			stashes: [],
			...refs,
		});
		host.seedResponse("list_remotes", [aRemoteName("origin")]);
		this.#view = render(SidebarOnRefs, {
			props: {
				...sidebarOf("/test/repo"),
				...props,
				changes,
			},
			context: clockContext(scheduler),
		});
	}

	async update(
		props: Partial<ComponentProps<typeof SidebarOnRefs>>,
	): Promise<void> {
		await this.#view.rerender(props);
	}

	async pressSection(heading: string): Promise<void> {
		await fireEvent.click(await screen.findByText(heading));
	}

	async search(text: string): Promise<void> {
		await fireEvent.input(
			screen.getByRole("textbox", { name: "Filter branches, tags, stashes" }),
			{ target: { value: text } },
		);
	}

	async doubleClick(name: string): Promise<void> {
		await fireEvent.dblClick(await screen.findByText(name));
	}

	async createBranch(name: string): Promise<void> {
		await fireEvent.click(await screen.findByLabelText("Create new branch"));
		await fireEvent.input(this.newBranchName(), { target: { value: name } });
		await fireEvent.click(screen.getByRole("button", { name: "Create" }));
	}

	/** Answers the form that a branch's Rename opens. */
	async renameTo(name: string): Promise<void> {
		await fireEvent.input(await screen.findByLabelText(/^New name/), {
			target: { value: name },
		});
		await fireEvent.click(
			screen.getByRole("button", { name: "Rename branch" }),
		);
	}

	newBranchName(): HTMLElement {
		return screen.getByRole("textbox", { name: "New branch name" });
	}

	async press(label: string): Promise<void> {
		await fireEvent.click(await screen.findByLabelText(label));
	}

	async choose(item: string, name: string): Promise<void> {
		const menu = this.#host.contextMenu;
		await fireEvent.contextMenu(await screen.findByText(name));
		await waitFor(() => {
			if (!menu.offers(item)) throw new Error(`The menu offers no "${item}"`);
		});
		menu.choose(item);
	}
}
