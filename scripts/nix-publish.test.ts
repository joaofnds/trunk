import { describe, expect, it } from "vitest";
import { NixRemote } from "./nix-remote.js";

describe("nix-publish.sh", () => {
	it("puts the first release on the branch and under its tag", async () => {
		const remote = await NixRemote.withoutReleases();

		const status = await remote.publish({ version: "0.9.0" });

		expect(status).toEqual(0);
		expect(remote.files("nix")).toEqual(["flake.nix", "release.json"]);
		expect(remote.version("nix")).toEqual("0.9.0");
		expect(remote.version("nix-v0.9.0")).toEqual("0.9.0");
	});

	it("moves the branch to the next release and keeps the one before", async () => {
		const remote = await NixRemote.withoutReleases();
		await remote.publish({ version: "0.9.0" });

		const status = await remote.publish({ version: "0.10.0" });

		expect(status).toEqual(0);
		expect(remote.commits("nix")).toEqual(["trunk 0.10.0", "trunk 0.9.0"]);
		expect(remote.version("nix-v0.10.0")).toEqual("0.10.0");
		expect(remote.version("nix-v0.9.0")).toEqual("0.9.0");
	});

	it("only tags a release that a newer one overtook", async () => {
		const remote = await NixRemote.withoutReleases();
		await remote.publish({ version: "0.10.0" });

		const status = await remote.publish({ version: "0.9.0", latest: "0.10.0" });

		expect(status).toEqual(0);
		expect(remote.commits("nix")).toEqual(["trunk 0.10.0"]);
		expect(remote.version("nix-v0.9.0")).toEqual("0.9.0");
	});

	it("publishes a release on a rerun after its push to the branch was refused", async () => {
		const remote = await NixRemote.withoutReleases();
		await remote.publish({ version: "0.9.0" });
		await remote.refuseBranchOnce();

		const refused = await remote.publish({ version: "0.10.0" });
		const rerun = await remote.publish({ version: "0.10.0" });

		expect(refused).toEqual(1);
		expect(rerun).toEqual(0);
		expect(remote.version("nix")).toEqual("0.10.0");
		expect(remote.version("nix-v0.10.0")).toEqual("0.10.0");
	});

	it("changes nothing for a release that is already published", async () => {
		const remote = await NixRemote.withoutReleases();
		await remote.publish({ version: "0.9.0" });

		const status = await remote.publish({ version: "0.9.0" });

		expect(status).toEqual(0);
		expect(remote.commits("nix")).toEqual(["trunk 0.9.0"]);
		expect(remote.tags()).toEqual(["nix-v0.9.0"]);
	});
});
