import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import type { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import BranchSidebar from "../../components/sidebar/BranchSidebar.svelte";
import type { RefsResponse } from "../../lib/command-replies.js";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

interface SidebarOptions {
	readonly refs: Partial<RefsResponse>;
	readonly props?: Partial<ComponentProps<typeof BranchSidebar>>;
	readonly scheduler?: FakeScheduler;
}

/** The sidebar of `/test/repo`, used the way a user does. */
export class Sidebar {
	readonly #host: RepositoryReadHost;
	readonly #view: ReturnType<typeof render>;

	constructor(
		host: RepositoryReadHost,
		{ refs, props, scheduler }: SidebarOptions,
	) {
		this.#host = host;
		host.seedResponse("list_refs", {
			local: [],
			remote: [],
			tags: [],
			stashes: [],
			...refs,
		});
		host.seedResponse("list_remotes", ["origin"]);
		this.#view = render(BranchSidebar, {
			props: {
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				...props,
			},
			context: scheduler ? new Map([[SCHEDULER, scheduler]]) : undefined,
		});
	}

	async update(
		props: Partial<ComponentProps<typeof BranchSidebar>>,
	): Promise<void> {
		await this.#view.rerender(props);
	}

	async openSection(heading: string): Promise<void> {
		await fireEvent.click(await screen.findByText(heading));
	}

	async doubleClick(name: string): Promise<void> {
		await fireEvent.dblClick(await screen.findByText(name));
	}

	async createBranch(name: string): Promise<void> {
		await fireEvent.click(await screen.findByLabelText("Create new branch"));
		const input = screen.getByTestId("branch-create-input");
		await fireEvent.input(input, { target: { value: name } });
		await fireEvent.keyDown(input, { key: "Enter" });
	}

	/** Presses the button labelled `label` once it is shown. */
	async press(label: string): Promise<void> {
		await fireEvent.click(await screen.findByLabelText(label));
	}

	/** Picks `item` from the menu of the row named `name`. */
	async choose(item: string, name: string): Promise<void> {
		const menu = this.#host.contextMenu;
		await fireEvent.contextMenu(await screen.findByText(name));
		await waitFor(() => {
			if (!menu.offers(item)) throw new Error(`The menu offers no "${item}"`);
		});
		menu.choose(item);
	}
}
