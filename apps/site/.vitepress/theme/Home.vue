<script setup lang="ts">
import { OPENING, createDemo } from '../../src/demo/demo';
import { DESKS } from '../../src/demo/desks';
import { BROADCAST, LISTEN, MANIFEST, MODULE, REFUSED } from '../../src/figures';
import { REPOSITORY } from '../../src/links';
import CodeFigure from './CodeFigure.vue';
import DemoDesk from './DemoDesk.vue';
import SiteHeader from './SiteHeader.vue';
import StateMark from './StateMark.vue';

const controls = createDemo();
const { demo } = controls;

/** Every name the headline can have, each of which fits on one line. */
const NAMES = [OPENING, ...DESKS.flatMap(({ rows }) => rows.map(({ id }) => id))].map((name) =>
  name.replaceAll(' ', '\u00a0'),
);
</script>

<template>
  <div class="sky">
    <SiteHeader />
    <div class="hero wrap stack">
      <div class="open stack">
        <h1>
          <span>
            Nobody should have to type <span class="name">{{ demo.shown.headline }}</span> into six
            windows.
          </span>
          <!-- Room for each name, so that a click never moves the page. -->
          <span
            v-for="name in NAMES"
            :key="name"
            class="room"
            aria-hidden="true"
            :data-text="`Nobody should have to type ${name} into six windows.`"
          />
        </h1>
        <div class="pitch columns">
          <p class="lead">
            Qordia is a free, open-source program for Windows. It runs your company's web apps side
            by side, each in its own window, and links them, so that when you pick a customer in
            one, the others turn to it.
          </p>
          <div class="start stack">
            <p class="actions">
              <a class="button" href="/docs/">Read the docs</a>
              <a class="plain" :href="REPOSITORY">See the source</a>
            </p>
            <p class="small">
              A release candidate is out: <code>npx create-qordia my-desk</code> needs only Node.js.
            </p>
          </div>
        </div>
      </div>
      <DemoDesk :controls="controls" />
    </div>
  </div>

  <main id="content">
    <section class="band wrap columns">
      <div class="stack narrow">
        <h2>Your web apps have never met.</h2>
        <p>
          Watch somebody in support, sales or trading for an hour and you'll see them copy a name
          out of one browser tab and paste it into the next. There's nothing wrong with the apps.
          They just don't know about each other.
        </p>
        <p>
          Qordia is the program that introduces them. It opens the web apps you already have in
          proper windows, and passes along whatever somebody is working on. Next morning, the
          windows are back where they were.
        </p>
        <p>
          It runs on your own computers, and what it saves stays there or goes to your own servers.
          There's no account to set up and nothing to pay.
        </p>
      </div>
      <div class="scroll wide">
        <table aria-label="Who Qordia is for">
          <thead>
            <tr>
              <th scope="col" style="width: 32%">If you</th>
              <th scope="col">Qordia gives you</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Work in the apps</th>
              <td>
                The whole job on screen at once, and one click where there used to be a copy and six
                pastes
              </td>
            </tr>
            <tr>
              <th scope="row">Run a small company</th>
              <td>A shared desk for the team, described in one file. It needs no server</td>
            </tr>
            <tr>
              <th scope="row">Look after IT</th>
              <td>
                A say in which desks open, how people sign in and what gets written down.
                <a href="/it">For IT</a>
              </td>
            </tr>
            <tr>
              <th scope="row">Build web apps</th>
              <td>
                An FDC3 3.0 desktop agent. Your app joins in with a few lines, in whatever framework
                it uses. <a href="/docs/">Docs</a>
              </td>
            </tr>
            <tr>
              <th scope="row">Want to change it</th>
              <td>
                A small core in Rust, with the rest in modules you can replace.
                <a href="#contribute">Contribute</a>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="band wrap after">
      <h2 style="max-width: 20em">The whole desk fits in a file you could email to somebody.</h2>
      <div class="columns">
        <CodeFigure class="manifest" :number="1" caption="A complete support desk.">
          <div class="sheet">
            <div v-for="{ code, note } in MANIFEST" :key="note" class="part columns">
              <pre tabindex="0"><code>{{ code }}</code></pre>
              <p>{{ note }}</p>
            </div>
          </div>
        </CodeFigure>
        <div class="stack beside">
          <p>
            The file is called <code>qordia.json</code>, and Fig. 1 is all of one. It says which web
            apps are on the desk, where each of them lives, and which ones open together.
          </p>
          <p>
            Put it on your web server and everybody who opens it gets the same desk. Edit it, and
            they have the new desk the next time they start Qordia. There is one Qordia program for
            everybody, so nothing has to be built or packaged in between.
          </p>
          <p>
            A team of five can keep the file in a shared folder and stop there, with no sign-in and
            no database. Both are there later, if somebody asks for them.
          </p>
          <p><a href="/docs/manifest">Every field of the manifest</a></p>
        </div>
      </div>
    </section>

    <section class="band wrap after">
      <h2>We didn't invent the wiring.</h2>
      <div class="columns">
        <div class="stack beside">
          <p>
            Apps on the desk talk over FDC3 3.0, an open standard that came out of finance and is
            looked after by FINOS. We implement it and add nothing: <code>window.fdc3</code> is only
            what the standard says.
          </p>
          <p>
            An app written for another FDC3 3.0 desktop runs here as it is. So does one written for
            2.x, unless it makes a call that 3.0 dropped.
          </p>
          <p>If your app has never heard of FDC3, these two figures are the job.</p>
        </div>
        <CodeFigure
          class="third"
          :number="2"
          caption="What the customer list had to add."
          :code="BROADCAST"
        />
        <CodeFigure
          class="third"
          :number="3"
          caption="What the orders app had to add, in React."
          :code="LISTEN"
        />
      </div>
    </section>

    <div style="background: var(--mint)">
      <section class="band wrap">
        <h2 style="max-width: 17em">Then somebody from IT asks what it's allowed to do.</h2>
        <div class="columns">
          <div class="stack beside">
            <p>
              They decide that, in Group Policy or Intune, and what they decide beats both the
              manifest and the person at the desk.
            </p>
            <p>
              When policy stops something, the message names the setting that did it and says what
              would let it through. Whoever picks up the phone has something to go on.
            </p>
          </div>
          <CodeFigure
            class="wide message"
            :number="4"
            caption="A desk from an address that IT has not allowed."
            :code="REFUSED"
          />
        </div>
        <div class="scroll" tabindex="0">
          <table aria-label="What IT can control" style="min-width: 620px">
            <thead>
              <tr>
                <th scope="col" style="width: 30%">They ask</th>
                <th scope="col">You say</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row">Can people open any desk they like?</th>
                <td>Only from addresses on your list, or signed with your key</td>
              </tr>
              <tr>
                <th scope="row">Whose login is it?</th>
                <td>
                  Yours, over OpenID Connect, in the person's own browser. The refresh token never
                  reaches a web page
                </td>
              </tr>
              <tr>
                <th scope="row">Where does the data sit?</th>
                <td>On the computer, or in your own Postgres, SQL Server, MongoDB or S3</td>
              </tr>
              <tr>
                <th scope="row">Can we see what happened?</th>
                <td>
                  Every start, sign-in and refusal is in an audit file that shows tampering. Copies
                  can go to your SIEM
                </td>
              </tr>
              <tr>
                <th scope="row">Will it get through our proxy?</th>
                <td>
                  It uses the computer's proxy settings, signs in as the Windows user, and copes
                  with TLS inspection
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p><a href="/it">The page to take to the security review</a></p>
      </section>
    </div>

    <section class="band wrap columns">
      <div class="stack half">
        <h2>If you don't like our dock, take it off.</h2>
        <p>
          The dock is a module. So is the launcher, the box that asks which app should open
          something, the notifications, the settings page and the inspector. All of them are built
          on the public module API and nothing else, so whatever ours can do, yours can.
        </p>
        <p>
          Colours, type and sounds live apart from all that, in a theme: a package with no code in
          it that restyles the lot.
        </p>
        <p><a href="/docs/modules">Write a module</a></p>
      </div>
      <CodeFigure
        class="module"
        :number="5"
        caption="All the code in a module that writes down whatever is said on channel 1."
        :code="MODULE"
      />
    </section>

    <div style="background: var(--pale)">
      <section id="status" class="band wrap">
        <h2 style="max-width: 18em">What you would otherwise find out in week two of the pilot.</h2>
        <p>
          Qordia is at its first release candidate. This is where each part stood in December 2026.
        </p>
        <div class="scroll" tabindex="0">
          <table aria-label="What works today" style="min-width: 720px">
            <thead>
              <tr>
                <th scope="col" style="width: 36%">Part</th>
                <th scope="col" style="width: 20%">State</th>
                <th scope="col">What we have to show for it</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row">The FDC3 3.0 agent</th>
                <td><StateMark done="all">Works</StateMark></td>
                <td>
                  It passes all 137 tests of the FINOS conformance suite, on Windows 11.
                  <a href="/docs/conformance">The run</a>
                </td>
              </tr>
              <tr>
                <th scope="row">Layouts and state in your database</th>
                <td><StateMark done="all">Works</StateMark></td>
                <td>
                  Our services for four databases pass one test suite. You can run it against your
                  own service
                </td>
              </tr>
              <tr>
                <th scope="row">Modules, themes and translations</th>
                <td><StateMark done="all">Works</StateMark></td>
                <td>Our own dock is one of the modules</td>
              </tr>
              <tr>
                <th scope="row">Policy, audit and corporate proxies</th>
                <td><StateMark done="half">Windows only</StateMark></td>
                <td>
                  Tested with the real program on Windows. Written for macOS and never run there
                </td>
              </tr>
              <tr>
                <th scope="row">Cookies kept apart by app, copy protection, and roles</th>
                <td><StateMark done="half">Windows only</StateMark></td>
                <td>
                  Tested with the real program on Windows. Nobody has tried roles with Entra ID or
                  Okta yet
                </td>
              </tr>
              <tr>
                <th scope="row">Building a desk with an AI coding tool</th>
                <td><StateMark done="half">Works</StateMark></td>
                <td>
                  A new desk tells the tool its rules, and <code>qordia mcp</code> checks its
                  changes as the runtime would. Tested in Claude Code and with the MCP Inspector,
                  not yet in Cursor or Copilot.
                  <a href="/docs/ai-coding-tools">How</a>
                </td>
              </tr>
              <tr>
                <th scope="row">AI agents as apps on the desk</th>
                <td><StateMark done="half">Read only</StateMark></td>
                <td>
                  An agent uses only the tools its desk lists, and each use has an audit record. It
                  changes nothing yet: that waits for a way to ask the user.
                  <a href="/docs/agents">What it may do</a>
                </td>
              </tr>
              <tr>
                <th scope="row">Citrix, Azure Virtual Desktop, accessibility</th>
                <td><StateMark done="none">Next</StateMark></td>
                <td>Nobody has tested these yet</td>
              </tr>
              <tr>
                <th scope="row">Node.js services that join the desk</th>
                <td><StateMark done="none">After that</StateMark></td>
                <td>Designed, not started</td>
              </tr>
              <tr>
                <th scope="row">One-line install, signed releases, updates</th>
                <td><StateMark done="half">Release candidate</StateMark></td>
                <td>
                  Release candidates of 0.1.0 are out, and the CLI fetches the runtime, so nobody
                  needs Rust. Each version the launcher or the CLI fetches is checked against its
                  release's signed statement. The MSIs are not signed with Authenticode yet.
                  <a href="/docs/security/releases">How</a>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </div>

    <div class="dark" style="background: var(--blue)">
      <section id="contribute" class="band wrap">
        <h2 style="max-width: 19em">
          We keep functions under sixty lines, and we are not flexible about it.
        </h2>
        <div class="columns">
          <div class="stack beside">
            <p>
              The middle of Qordia is Rust, written to rules adapted from the ten that JPL drew up
              for safety-critical code. Most of what surrounds it is TypeScript: the SDKs, the
              modules, the storage servers.
            </p>
            <p>
              Tools catch most of the rules before a person has to, which leaves the review for your
              idea. The decision records say what we chose and why, so you can argue with the
              reasoning and not just the code.
            </p>
            <p class="actions">
              <a class="button" href="/docs/contributing">Find something to work on</a>
              <a class="plain" href="/docs/adr/">Read the decisions</a>
            </p>
          </div>
          <div class="scroll wide">
            <table aria-label="House rules">
              <thead>
                <tr>
                  <th scope="col" style="width: 66%">House rule</th>
                  <th scope="col">Who catches you</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <th scope="row">No function over 60 lines, no more than 7 arguments</th>
                  <td>clippy</td>
                </tr>
                <tr>
                  <th scope="row">No unwrap, expect or panic outside tests</th>
                  <td>clippy</td>
                </tr>
                <tr>
                  <th scope="row">No unsafe code outside one small crate</th>
                  <td>the compiler</td>
                </tr>
                <tr>
                  <th scope="row">No copied code, down to 60 tokens</th>
                  <td>jscpd</td>
                </tr>
                <tr>
                  <th scope="row">The middle never touches Tauri, files or the network</th>
                  <td>our own xtask</td>
                </tr>
                <tr>
                  <th scope="row">No recursion, and a limit on every loop over outside data</th>
                  <td>a person</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.hero {
  gap: clamp(22px, 2.2vw, 32px);
  padding-top: clamp(18px, 2.2vw, 34px);
  padding-bottom: clamp(44px, 4vw, 60px);
}

.open {
  gap: clamp(16px, 1.6vw, 22px);
  container-type: inline-size;
}

h1 {
  display: grid;
  text-wrap: wrap;
}

h1 > * {
  grid-area: 1 / 1;
}

.room::before {
  visibility: hidden;
  content: attr(data-text);
}

@container (max-width: 420px) {
  h1 {
    text-wrap: balance;
  }
}

h1 .name {
  text-decoration: underline 0.07em;
  text-underline-offset: 0.12em;
  white-space: nowrap;
}

.pitch {
  gap: 18px 64px;
}

.lead {
  flex: 2 1 480px;
  min-width: 0;
  max-width: 46em;
  font-size: clamp(20px, 17px + 0.5vw, 24px);
  line-height: 1.45;
}

.start {
  flex: 1 1 340px;
  gap: 8px;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 24px;
}

.plain {
  display: inline-flex;
  align-items: center;
  min-height: 52px;
  font-weight: 600;
}

.band {
  padding-top: clamp(56px, 6.5vw, 92px);
  padding-bottom: clamp(56px, 6.5vw, 92px);
}

.band:not(.columns) {
  display: flex;
  flex-direction: column;
  gap: clamp(26px, 3vw, 42px);
}

/* A white section after another white one. */
.after {
  padding-top: 0;
}

h2 {
  font-size: clamp(30px, 18px + 2.3vw, 52px);
  line-height: 1.08;
  letter-spacing: -0.025em;
}

.narrow {
  flex: 5 1 360px;
}

.beside {
  flex: 4 1 320px;
}

.half {
  flex: 6 1 380px;
}

.wide {
  flex: 7 1 480px;
}

.manifest {
  flex: 7 1 520px;
}

.module {
  flex: 7 1 460px;
}

.third {
  flex: 4 1 340px;
}

.part {
  gap: 2px 28px;
}

.part pre {
  flex: 3 1 440px;
  min-width: 0;
  overflow-x: auto;
}

.part p {
  flex: 1 1 190px;
  padding: 1px 0 8px;
  color: var(--blue);
  font: italic 16px/1.4 var(--serif);
}

.message :deep(code) {
  font-size: 18px;
  font-weight: 400;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
