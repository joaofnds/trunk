import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import tls from "node:tls";

export const TAILNET_SUFFIX = "tail1234.ts.net";
const FOLDER = "TRUNK_TAILNET_CERTIFICATE";
const ROOT_EXTENSIONS = `basicConstraints=critical,CA:TRUE
keyUsage=critical,keyCertSign
`;
const LEAF_EXTENSIONS = `subjectAltName=DNS:*.${TAILNET_SUFFIX}
extendedKeyUsage=serverAuth
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
`;

export interface TailnetCertificate {
	readonly root: string;
	readonly served: tls.SecureContext;
}

/** Makes the certificate every other machine of a run serves, once, since it takes six
 *  `openssl` commands. */
export function makeCertificate(directory: string): void {
	const files = new CertificateFiles(directory);
	files.request("root", "Tailnet stand-in root", ROOT_EXTENSIONS);
	files.sign("root", ["-signkey", files.at("root.key")]);
	files.request("leaf", `*.${TAILNET_SUFFIX}`, LEAF_EXTENSIONS);
	files.sign("leaf", [
		"-CA",
		files.at("root.pem"),
		"-CAkey",
		files.at("root.key"),
		"-set_serial",
		"2",
	]);

	process.env[FOLDER] = directory;
}

export function madeCertificate(): TailnetCertificate {
	const directory = process.env[FOLDER];
	if (directory === undefined) {
		throw new Error("the global setup made no certificate for the tailnet");
	}

	const files = new CertificateFiles(directory);
	const served = tls.createSecureContext({
		key: readFileSync(files.at("leaf.key")),
		cert: readFileSync(files.at("leaf.pem")),
	});

	return { root: files.at("root.pem"), served };
}

class CertificateFiles {
	constructor(private readonly directory: string) {}

	at(name: string): string {
		return join(this.directory, name);
	}

	request(name: string, commonName: string, extensions: string): void {
		writeFileSync(this.at(`${name}.ext`), extensions);
		openssl([
			"ecparam",
			"-name",
			"prime256v1",
			"-genkey",
			"-noout",
			"-out",
			this.at(`${name}.key`),
		]);
		openssl([
			"req",
			"-new",
			"-key",
			this.at(`${name}.key`),
			"-subj",
			`/CN=${commonName}`,
			"-out",
			this.at(`${name}.csr`),
		]);
	}

	/** Writes the certificate `name` asked for, signed by what `signer` names. The
	 *  digest is named because macOS rejects the weaker one some versions of
	 *  LibreSSL choose. */
	sign(name: string, signer: readonly string[]): void {
		openssl([
			"x509",
			"-req",
			"-in",
			this.at(`${name}.csr`),
			...signer,
			"-sha256",
			"-days",
			"1",
			"-extfile",
			this.at(`${name}.ext`),
			"-out",
			this.at(`${name}.pem`),
		]);
	}
}

function openssl(args: readonly string[]): void {
	execFileSync("openssl", args, { stdio: ["ignore", "ignore", "pipe"] });
}
