import { HOME_PREFIX } from "./harness/host-client.js";
import { cliBinary, hostBinary } from "./harness/host-environment.js";
import { RunFolder } from "./harness/run-folder.js";
import { makeCertificate } from "./harness/tailnet-certificate.js";

export function setup(): () => Promise<void> {
	const run = RunFolder.create();
	process.env[HOME_PREFIX] = run.homePrefix;
	process.env.TRUNK_APP_HOST = run.ownCopyOf(hostBinary());
	process.env.TRUNK_CLI = run.ownCopyOf(cliBinary());
	makeCertificate(run.folder("tailnet"));

	return () => run.remove();
}
