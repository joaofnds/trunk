import { describe, expect, it } from "vitest";
import { BridgedHost, TOKEN } from "./bridged-host.js";

describe("measurement bridge router", () => {
	it("dispatches an invoke that carries the run's token", async () => {
		const host = new BridgedHost();

		const reply = await host.invoke('{"cmd":"open_repo","args":{}}', {
			token: TOKEN,
		});

		expect(reply.status).toBe(200);
		expect(host.commands).toEqual(["open_repo"]);
	});

	it("refuses an invoke with no token before it reaches the host", async () => {
		const host = new BridgedHost();

		const reply = await host.invoke('{"cmd":"discard_all","args":{}}');

		expect(reply.status).toBe(403);
		expect(host.commands).toEqual([]);
	});

	it("refuses an invoke whose token is wrong before it reaches the host", async () => {
		const host = new BridgedHost();

		const reply = await host.invoke('{"cmd":"reset_to_commit","args":{}}', {
			token: "guessed",
		});

		expect(reply.status).toBe(403);
		expect(host.commands).toEqual([]);
	});

	it("guards the state-carrying reads with the same token", async () => {
		const host = new BridgedHost();

		const home = await host.get("/home");
		const events = await host.get("/events");

		expect(home.status).toBe(403);
		expect(events.status).toBe(403);
	});

	it.each([
		["is malformed", "{"],
		["names no command", '{"args":{}}'],
	])("answers a body that %s with 400", async (_, body) => {
		const host = new BridgedHost();

		const reply = await host.invoke(body, { token: TOKEN });

		expect(reply.status).toBe(400);
		expect(host.commands).toEqual([]);
	});

	it("drains each queued event exactly once", async () => {
		const host = new BridgedHost();
		host.events.add({ event: "a", payload: 1 });

		const first = await host.get("/events", { token: TOKEN });
		const second = await host.get("/events", { token: TOKEN });

		expect(JSON.parse(first.body)).toEqual([{ event: "a", payload: 1 }]);
		expect(JSON.parse(second.body)).toEqual([]);
	});

	it("reports a host failure as a handled result, not a transport error", async () => {
		const host = new BridgedHost(new Error("no such repo"));

		const reply = await host.invoke('{"cmd":"open_repo","args":{}}', {
			token: TOKEN,
		});

		expect(reply.status).toBe(200);
		expect(JSON.parse(reply.body)).toEqual({
			ok: false,
			error: "Error: no such repo",
		});
	});

	it("hands the page the error a command failed with", async () => {
		const refusal = { code: "graph_changed", message: "the graph changed" };
		const host = new BridgedHost(refusal);

		const reply = await host.invoke('{"cmd":"get_commit_stats","args":{}}', {
			token: TOKEN,
		});

		expect(JSON.parse(reply.body)).toEqual({ ok: false, error: refusal });
	});

	it("has no route for anything else", async () => {
		const reply = await new BridgedHost().get("/../etc/passwd", {
			token: TOKEN,
		});

		expect(reply.status).toBe(404);
	});
});
