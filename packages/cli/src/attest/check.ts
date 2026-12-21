/**
 * What the attestations of a file say of it: that Qordia's Release workflow built it from a tag on
 * GitHub's runners, and which SBOMs describe it (docs/security/releases.md). Each attestation is an
 * in-toto statement in a Sigstore bundle, whose signature and certificate `Verify` checks: what a
 * step of the workflow writes can say anything, so where it was built comes from the certificate.
 */
import { REPOSITORY } from '../runtime/resolve';
import { asArray, field } from './json';

/** Who signs attestations on GitHub's runners: their OpenID Connect issuer. */
export const ISSUER = 'https://token.actions.githubusercontent.com';
export const SOURCE = `https://github.com/${REPOSITORY}`;
/** The workflow that builds Qordia's releases, as a signer's identity names it. */
export const RELEASE_WORKFLOW = `${SOURCE}/.github/workflows/release.yml`;
export const PROVENANCE = 'https://slsa.dev/provenance/v1';
export const CYCLONEDX = 'https://cyclonedx.org/bom';
/** The ref a release is built from, by default: any tag `v<version>`. */
const TAGS = 'refs/tags/v';

/** What the certificate that signs a bundle says of the run that signed it. */
export interface Signed {
  readonly issuer: string | undefined;
  /** The workflow that signed it, at its ref. */
  readonly subjectAlternativeName: string | undefined;
  readonly repository: string | undefined;
  /** `github-hosted` or `self-hosted`. */
  readonly runner: string | undefined;
  readonly ref: string | undefined;
  readonly commit: string | undefined;
  readonly run: string | undefined;
}

/**
 * Checks the signature of `bundle`, and its entries in the logs Sigstore keeps, and says what its
 * certificate says. Throws if they do not verify.
 */
export type Verify = (bundle: unknown) => Signed;

/** Where a file was built. */
export interface Built {
  readonly ref: string;
  readonly commit: string;
  readonly run: string;
}

/** An SBOM that describes a file. */
export interface Described {
  readonly name: string;
  readonly specVersion: string;
  readonly components: number;
}

/**
 * What `bundles` say of the file whose SHA-256 is `digest`, once `verify` checks each: where it
 * was built, and the SBOMs of it. Each must be signed by the Release workflow at `ref`, or at a tag
 * `v<version>` if none, of Qordia's repository on GitHub's runners. Fails unless one is its
 * provenance. Attestations of other kinds, as GitHub's of a release, are left out.
 */
export function checkAttested(
  digest: string,
  bundles: readonly unknown[],
  verify: Verify,
  ref?: string,
): { built: Built; sboms: Described[] } {
  const refused: string[] = [];
  let built: Built | undefined;
  const sboms: Described[] = [];
  for (const bundle of bundles) {
    const statement = statementOf(bundle);
    if (statement === undefined || !statement.digests.includes(digest)) continue;
    const signed = signerOf(bundle, verify, ref);
    if (typeof signed === 'string') {
      refused.push(`a ${statement.predicateType} attestation of it ${signed}`);
    } else if (statement.predicateType === PROVENANCE) {
      built = { ref: String(signed.ref), commit: String(signed.commit), run: String(signed.run) };
    } else {
      sboms.push(described(statement.predicate));
    }
  }
  if (built === undefined) {
    const why = refused.length > 0 ? refused.join('; ') : 'no attestation names it';
    throw new Error(`nothing shows Qordia's Release workflow built it: ${why}`);
  }
  return { built, sboms };
}

interface Statement {
  readonly predicateType: string;
  readonly digests: readonly string[];
  readonly predicate: unknown;
}

/** The provenance or SBOM that `bundle` signs, if it is one. */
function statementOf(bundle: unknown): Statement | undefined {
  const envelope = field(field(bundle, 'dsseEnvelope'), 'payload');
  if (typeof envelope !== 'string') return undefined;
  let parsed: unknown;
  try {
    parsed = JSON.parse(Buffer.from(envelope, 'base64').toString('utf8'));
  } catch {
    return undefined;
  }
  const predicateType = field(parsed, 'predicateType');
  if (predicateType !== PROVENANCE && predicateType !== CYCLONEDX) return undefined;
  const digests = asArray(field(parsed, 'subject')).map((each) =>
    field(field(each, 'digest'), 'sha256'),
  );
  return {
    predicateType,
    digests: digests.filter((each): each is string => typeof each === 'string'),
    predicate: field(parsed, 'predicate'),
  };
}

/**
 * What the certificate of `bundle` says, if the Release workflow at `ref` signed it in Qordia's
 * repository on GitHub's runners, or else why not.
 */
function signerOf(bundle: unknown, verify: Verify, ref: string | undefined): Signed | string {
  let signed;
  try {
    signed = verify(bundle);
  } catch (error) {
    return `does not verify: ${(error as Error).message}`;
  }
  if (signed.issuer !== ISSUER) return `was not signed with GitHub's identity`;
  const name = signed.subjectAlternativeName ?? 'nobody';
  const at = ref === undefined ? undefined : `${RELEASE_WORKFLOW}@${ref}`;
  const ours = at === undefined ? name.startsWith(`${RELEASE_WORKFLOW}@${TAGS}`) : name === at;
  if (!ours) return `was signed by ${name}, not by ${at ?? `a tag's ${RELEASE_WORKFLOW}`}`;
  if (signed.repository !== SOURCE) return `was built in ${String(signed.repository)}`;
  if (signed.runner !== 'github-hosted') return `was built on a runner ${String(signed.runner)}`;
  return signed;
}

/** What the CycloneDX SBOM `bom` is of, and how many components it lists. */
function described(bom: unknown): Described {
  return {
    name: String(field(field(field(bom, 'metadata'), 'component'), 'name')),
    specVersion: String(field(bom, 'specVersion')),
    components: asArray(field(bom, 'components')).length,
  };
}
