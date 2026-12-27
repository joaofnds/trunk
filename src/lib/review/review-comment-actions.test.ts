import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReplyId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	addReply,
	deleteReply,
	deleteThread,
	editReply,
	editThread,
	setThreadState,
} from "./review-comment-actions.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts(
		"add_reply",
		"delete_thread",
		"edit_thread",
		"edit_reply",
		"delete_reply",
		"set_thread_state",
	);
});

describe(addReply, () => {
	it.each(["send", "hold"] as const)(
		"sends the repo path, thread id, text and %s to add_reply",
		async (delivery) => {
			await addReply("/repo", aThreadId("thread-1"), "looks good", delivery);

			expect(host.sent("add_reply")).toEqual([
				{
					path: "/repo",
					threadId: "thread-1",
					text: "looks good",
					delivery,
				},
			]);
		},
	);

	it("raises a toast and resolves, rather than rejecting, when the backend refuses", async () => {
		host.refuses("add_reply", {
			code: "store",
			message: "database is locked",
		});

		await expect(
			addReply("/repo", aThreadId("thread-1"), "too late", "send"),
		).resolves.toBe(false);
		expect(errorsShown()).toEqual(["database is locked"]);
	});
});

describe(deleteThread, () => {
	it("sends the repo path and thread id to delete_thread", async () => {
		await deleteThread("/repo", aThreadId("thread-1"));

		expect(host.sent("delete_thread")).toEqual([
			{
				path: "/repo",
				id: "thread-1",
			},
		]);
	});

	it("raises a toast and resolves, rather than rejecting, when the backend refuses", async () => {
		host.refuses("delete_thread", {
			code: "store",
			message: "database is locked",
		});

		await expect(
			deleteThread("/repo", aThreadId("thread-1")),
		).resolves.toBeUndefined();
		expect(errorsShown()).toEqual(["database is locked"]);
	});
});

describe(editThread, () => {
	it("sends the repo path, comment id and text to edit_thread", async () => {
		await editThread("/repo", aThreadId("thread-1"), "sharper");

		expect(host.sent("edit_thread")).toEqual([
			{
				path: "/repo",
				id: "thread-1",
				text: "sharper",
			},
		]);
	});

	it("raises a toast and returns false when the backend refuses", async () => {
		host.refuses("edit_thread", {
			code: "store",
			message: "database is locked",
		});

		await expect(
			editThread("/repo", aThreadId("thread-1"), "too late"),
		).resolves.toBe(false);
		expect(errorsShown()).toEqual(["database is locked"]);
	});
});

describe(editReply, () => {
	it("sends the repo path, reply id and text to edit_reply", async () => {
		await editReply("/repo", aReplyId("reply-1"), "corrected");

		expect(host.sent("edit_reply")).toEqual([
			{
				path: "/repo",
				id: "reply-1",
				text: "corrected",
			},
		]);
	});

	it("raises a toast and returns false when the backend refuses", async () => {
		host.refuses("edit_reply", {
			code: "store",
			message: "database is locked",
		});

		await expect(
			editReply("/repo", aReplyId("reply-1"), "too late"),
		).resolves.toBe(false);
		expect(errorsShown()).toEqual(["database is locked"]);
	});
});

describe(deleteReply, () => {
	it("deletes the reply once the user agrees", async () => {
		host.dialog.confirms();

		await deleteReply("/repo", aReplyId("reply-1"));

		expect(host.dialog.questions).toHaveLength(1);
		expect(host.sent("delete_reply")).toEqual([
			{
				path: "/repo",
				id: "reply-1",
			},
		]);
	});

	it("keeps the reply when the user does not agree", async () => {
		host.dialog.dismisses();

		await deleteReply("/repo", aReplyId("reply-1"));

		expect(host.commands).not.toContain("delete_reply");
	});

	it("raises a toast and resolves when the backend refuses the delete", async () => {
		host.dialog.confirms();
		host.refuses("delete_reply", {
			code: "store",
			message: "database is locked",
		});

		await expect(
			deleteReply("/repo", aReplyId("reply-1")),
		).resolves.toBeUndefined();
		expect(errorsShown()).toEqual(["database is locked"]);
	});
});

describe(setThreadState, () => {
	it("sends the repo path, id and target state to set_thread_state", async () => {
		await setThreadState("/repo", aThreadId("thread-1"), "done");

		expect(host.sent("set_thread_state")).toEqual([
			{
				path: "/repo",
				id: "thread-1",
				next: "done",
			},
		]);
	});

	it("raises a toast and resolves when the transition is illegal", async () => {
		host.refuses("set_thread_state", {
			code: "illegal_transition",
			message: "addressed can only be claimed by an agent",
		});

		await expect(
			setThreadState("/repo", aThreadId("thread-1"), "done"),
		).resolves.toBeUndefined();
		expect(errorsShown()).toEqual([
			"addressed can only be claimed by an agent",
		]);
	});
});
