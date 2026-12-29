import { render } from "@testing-library/svelte";
import UpdatePanel from "../../../components/updates/UpdatePanel.svelte";
import type { UpdateStatus } from "../../../lib/command-replies.js";

export const ready: UpdateStatus = {
	phase: "ready",
	current_version: "1.0.0",
	version: "2.0.0",
	notes: "<script>untrusted release notes</script>",
	message: null,
	downloaded: 100,
	total: 100,
	eligible: true,
};

export function showUpdatePanel(
	status = ready,
	{
		frozen = false,
		confirmVersion = null as string | null,
		waiting = false,
	} = {},
) {
	const calls: string[] = [];
	const view = render(UpdatePanel, {
		props: {
			status,
			frozen,
			waiting,
			busy: false,
			error: null,
			onretry: undefined,
			confirmVersion,
			onconfirm: (version: string) => calls.push(`confirm:${version}`),
			onconfirmcancel: () => calls.push("confirm-cancel"),
			onwaitcancel: () => calls.push("wait-cancel"),
			onclose: () => calls.push("close"),
			oncheck: () => calls.push("check"),
			ondownload: (version: string) => calls.push(`download:${version}`),
			onrestart: (version: string) => calls.push(`restart:${version}`),
			oncancel: () => calls.push("cancel"),
		},
	});

	return { calls, ...view };
}

export const manual: UpdateStatus = {
	...ready,
	phase: "available",
	eligible: false,
};

export function showPanelStartingWork() {
	const view = showUpdatePanel(manual);
	view.rerender({ oncheck: () => view.rerender({ busy: true }) });

	return view;
}
