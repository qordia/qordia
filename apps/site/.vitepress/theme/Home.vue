<script setup lang="ts">
import { createDemo } from '../../src/demo/demo';
import { MANIFEST, MODULE, REFUSED } from '../../src/figures';
import { REPOSITORY } from '../../src/links';
import { WHAT } from '../../src/what';
import AgentDesk from './AgentDesk.vue';
import ChannelDot from './ChannelDot.vue';
import CodeFigure from './CodeFigure.vue';
import DemoDesk from './DemoDesk.vue';
import OneClick from './OneClick.vue';
import SiteHeader from './SiteHeader.vue';
import StateMark from './StateMark.vue';

const controls = createDemo();
const { demo, warm } = controls;

/** The runtime is big, so it loads once somebody is about to press something. */
function onReach({ target }: Event): void {
  if (target instanceof Element && target.closest('button') !== null) warm();
}
</script>

<template>
  <div class="dark" @pointerover="onReach" @focusin="onReach">
    <SiteHeader />
    <div class="hero wrap">
      <div class="open">
        <h1>Turn your web apps into one desktop.</h1>
        <p class="lead">
          Qordia is a free, open-source platform that runs web apps and micro-frontends in native
          windows, and links them. Pick a customer in one, and the others turn to it.
        </p>
        <p class="actions">
          <a class="button" href="/docs/start">Build a desk</a>
          <a class="plain" :href="REPOSITORY">See the source</a>
        </p>
        <p class="small">
          <code>npx create-qordia my-desk</code><br />
          A release candidate is out, for Windows. It needs only Node.js.<br />
          <a href="/docs/platforms#macos">macOS is in beta.</a>
        </p>
      </div>
      <DemoDesk :controls="controls" />
    </div>
  </div>

  <main id="content">
    <!-- What the page's own cord reaches: the parts that hear the desk above. -->
    <div class="live" @pointerover="onReach" @focusin="onReach">
      <section id="what" class="band wrap">
        <h2>You bring the apps. The rest is here.</h2>
        <p>
          It's for one developer with a web app or two, and for a company with the apps of many
          teams.
        </p>
        <table aria-label="What Qordia does" class="what">
          <tbody>
            <tr v-for="{ part, what, href, more } in WHAT" :key="part">
              <th scope="row">{{ part }}</th>
              <td>
                {{ what }} <a :href="href">{{ more }}</a>
              </td>
            </tr>
          </tbody>
        </table>
      </section>

      <section class="band wrap">
        <ChannelDot class="tap" :channel="1" aria-hidden="true" />
        <h2>What one click does</h2>
        <p>
          The red line is channel 1. This page is a window on it too, so what's beside the line
          changes when you click.
        </p>
        <div class="columns story">
          <p>
            Watch somebody in support, sales or trading for an hour and you'll see them copy a name
            out of one browser tab and paste it into the next. There's nothing wrong with the apps.
            They've just never met.
          </p>
          <p>
            Qordia introduces them, and we didn't invent the wiring. It's
            <a href="/docs/fdc3">FDC3 3.0</a>, an open standard looked after by FINOS. An app
            written for another FDC3 3.0 desktop runs here as it is. So does one written for 2.x,
            unless it makes a call that 3.0 dropped.
          </p>
        </div>
        <OneClick :controls="controls" />
        <p class="small aside">
          The three apps are made up. The program passing the messages is the one inside Qordia,
          compiled to WebAssembly. Its ids count up here, and on a real desk they're random.
        </p>
      </section>

      <div class="panel">
        <section id="agents" class="band wrap">
          <ChannelDot class="tap" :channel="1" aria-hidden="true" />
          <h2>An AI agent is one more app, on a shorter leash.</h2>
          <div class="columns">
            <div class="stack beside">
              <p>
                Give an agent a place on the desk and it can read what the person is looking at,
                which is the message the windows just got. The desk's file lists the tools it may
                use and the kinds of message it may see. Nothing else reaches it.
              </p>
              <p>
                Before an agent changes anything, such as opening an app, Qordia asks the person in
                a window that no app can answer. Unless they say yes, it doesn't happen, and they
                can stop the agent from the tray.
              </p>
              <p>
                You bring the model. An agent asks it through the desk, which keeps the key, so no
                page has one to lose. Every tool an agent uses and every call of a model is written
                down for IT.
              </p>
              <p>
                Write your own from one that runs, and test it without a model. Or let Claude
                Desktop, VS Code or Cursor be it, with one command and no code. The person at the
                desk is asked before one comes in from outside. The release after 0.1.0-rc.3 brings
                one of ours, a chat that opens apps when you ask it to.
              </p>
              <p>
                <a href="/docs/agents">What an agent may do</a>,
                <a href="/docs/copilot">the copilot</a>,
                <a href="/docs/write-an-agent">write one</a>, or
                <a href="/docs/mcp">use the desk from Claude</a>
              </p>
            </div>
            <AgentDesk class="tools" :controls="controls" />
          </div>
        </section>
      </div>
      <i
        v-if="demo.flash > 0 && demo.on.one === 1"
        :key="demo.flash"
        class="pulse"
        aria-hidden="true"
      />
    </div>

    <section class="band wrap">
      <h2 style="max-width: 20em">The whole desk fits in a file you could email to somebody.</h2>
      <div class="columns">
        <CodeFigure class="manifest" caption="A complete support desk, qordia.json">
          <div class="sheet">
            <div v-for="{ code, note } in MANIFEST" :key="note" class="part">
              <pre tabindex="0"><code>{{ code }}</code></pre>
              <p>{{ note }}</p>
            </div>
          </div>
        </CodeFigure>
        <div class="stack beside">
          <p>
            It says which web apps are on the desk, where each of them lives, and which ones open
            together. Put it on your web server, and everybody who opens it gets the same desk. Edit
            it, and they have the new one the next time they start.
          </p>
          <p>
            There is one Qordia program for everybody, so nothing has to be built or packaged in
            between. Drag one window up to another and
            <a href="/docs/windows">they snap together</a>, or drop it on the other's title bar and
            they share one window as tabs, once the release after 0.1.0-rc.3 is out. Next morning,
            the windows are back where each person left them, and anyone can save an arrangement
            they like under a name.
            <a href="/docs/save-state">What a desk keeps</a>
          </p>
          <p>
            A team of five can keep the file in a shared folder and stop there, with no server, no
            sign-in and nothing to pay. The rest is there later, if somebody asks for it.
          </p>
          <p><a href="/docs/manifest">Every field of the manifest</a></p>
        </div>
      </div>
    </section>

    <section class="band wrap after">
      <h2>You need Node.js. That's the list.</h2>
      <div class="columns">
        <div class="stack beside">
          <p>
            Nobody who builds a desk compiles Qordia, or installs Rust. The command line fetches the
            same signed program your users run, checks it, and opens your desk in it.
          </p>
          <p>
            A new desk also knows how to brief Claude Code, Codex, Cursor and Copilot. It holds its
            own rules for them, and <code>qordia mcp</code> lets them check their work the way
            Qordia would. <a href="/docs/ai-coding-tools">How that works</a>
          </p>
          <p><a href="/docs/cli">Every command</a></p>
        </div>
        <div class="wide">
          <table aria-label="Commands" class="commands">
            <tbody>
              <tr>
                <th scope="row"><code>npx create-qordia my-desk</code></th>
                <td>Two linked apps, in React, Vue, Svelte or plain JavaScript</td>
              </tr>
              <tr>
                <th scope="row"><code>npm run dev</code></th>
                <td>Opens the desk. Change an app's code, and its window reloads</td>
              </tr>
              <tr>
                <th scope="row"><code>npx qordia add app blotter</code></th>
                <td>One more app</td>
              </tr>
              <tr>
                <th scope="row"><code>npx qordia add module channel-log</code></th>
                <td>Something of your own around the apps, as the dock is</td>
              </tr>
              <tr>
                <th scope="row"><code>npx qordia add extension pricer --node</code></th>
                <td>
                  A program with no window that joins in. Also <code>--rust</code> and
                  <code>--dotnet</code>, which need their own tools
                </td>
              </tr>
              <tr>
                <th scope="row"><code>npx qordia validate</code></th>
                <td>What's wrong with the desk, on which line, and how to fix it</td>
              </tr>
              <tr>
                <th scope="row"><code>npm run package</code></th>
                <td>The desk for a web server. Add <code>-- --installer</code> for an installer</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </section>

    <div class="dark">
      <section class="band wrap">
        <h2>If you don't like our dock, take it off.</h2>
        <div class="columns">
          <div class="stack beside">
            <p>
              The dock is a module. So are the launcher, the box that asks which app should open
              something, the notifications, the settings and the inspector. All of them are built on
              the public module API and nothing else, so whatever ours can do, yours can.
            </p>
            <p>
              Colours, type and sounds live apart from that, in a theme: a package with no code in
              it that restyles the lot.
            </p>
            <p><a href="/docs/modules">Write a module</a></p>
          </div>
          <CodeFigure
            class="wide"
            caption="All the code of a module that writes down whatever is said on channel 1"
            :code="MODULE"
          />
        </div>
        <div class="photos">
          <figure>
            <img
              src="/photos/dock.png"
              width="432"
              height="52"
              alt="A short bar with a button for each of four apps, then search, notifications and settings. Two apps are open, and one of those shows its two windows."
              loading="lazy"
            />
            <figcaption>
              The dock, with a line under each open app and the two windows of one, each with its
              channel
            </figcaption>
          </figure>
          <figure>
            <img
              src="/photos/launcher.png"
              width="560"
              height="400"
              alt="A search box over a list of the desk's apps, workspaces and commands."
              loading="lazy"
            />
            <figcaption>The launcher, on Ctrl+Space</figcaption>
          </figure>
          <figure>
            <img
              src="/photos/inspector.png"
              width="620"
              height="400"
              alt="Tables of the desk's windows, its modules with their permissions, and its channels."
              loading="lazy"
            />
            <figcaption>The inspector, for developers</figcaption>
          </figure>
        </div>
      </section>
    </div>

    <section class="band wrap">
      <h2 style="max-width: 17em">Then somebody from IT asks what it's allowed to do.</h2>
      <div class="columns">
        <div class="stack beside">
          <p>
            They decide that, in Group Policy or Intune, and what they decide beats both the desk's
            file and the person sitting at it.
          </p>
          <p>
            When policy stops something, the message names the setting that did it and says what
            would let it through. Whoever picks up the phone has something to go on.
          </p>
          <p><a href="/it">The page to take to the security review</a></p>
        </div>
        <CodeFigure
          class="wide message"
          caption="A desk from an address that IT has not allowed"
          :code="REFUSED"
        />
      </div>
      <table aria-label="What IT can control">
        <thead>
          <tr>
            <th scope="col" style="width: 34%">They ask</th>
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
            <th scope="row">Can people take it out of the apps?</th>
            <td>
              You say where they may paste, whether they may print or save files, and whether
              screenshots come out black
            </td>
          </tr>
          <tr>
            <th scope="row">Can we keep AI agents off it?</th>
            <td>
              All of them, or all but the ones you name. You also say which models and MCP servers
              they may reach through the desk
            </td>
          </tr>
          <tr>
            <th scope="row">Can we see what happened?</th>
            <td>
              Starts, sign-ins, refusals, each tool an agent used, each model it asked and what the
              person answered go in an audit file. Its lines are chained, so a changed one shows.
              Copies can go to your SIEM
            </td>
          </tr>
          <tr>
            <th scope="row">Will it get through our proxy?</th>
            <td>
              It uses the computer's proxy settings, signs in as the Windows user, and copes with
              TLS inspection
            </td>
          </tr>
        </tbody>
      </table>
    </section>

    <div class="panel">
      <section id="status" class="band wrap">
        <h2>What works today, and what nobody has tried</h2>
        <p>
          Qordia is at its release candidates for 0.1.0. This is where each part stood in December
          2026, on Windows 11. For the Mac, read the last row.
        </p>
        <table aria-label="What works today">
          <thead>
            <tr>
              <th scope="col" style="width: 34%">Part</th>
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
                Our services for Postgres, SQL Server, MongoDB and S3 pass one test suite. You can
                run it against your own service. <a href="/docs/run-a-server">Run a server</a>
              </td>
            </tr>
            <tr>
              <th scope="row">Modules, themes and translations</th>
              <td><StateMark done="all">Works</StateMark></td>
              <td>Our own dock, launcher, settings and inspector are built with them</td>
            </tr>
            <tr>
              <th scope="row">Programs with no window, in Node.js, Rust or .NET</th>
              <td><StateMark done="half">Windows only</StateMark></td>
              <td>
                The conformance suite passes from Node.js too, but for the one test that needs a
                window. <a href="/docs/node">How they join</a>
              </td>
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
              <th scope="row">Coming back after a crash, and opening while your server is down</th>
              <td><StateMark done="half">Windows only</StateMark></td>
              <td>
                Our tests crash the pages, hang an app and take the server away. Only a signed desk
                opens without its server. <a href="/docs/resilience">What happens when</a>
              </td>
            </tr>
            <tr>
              <th scope="row">Building a desk with an AI coding tool</th>
              <td><StateMark done="half">Tried in one</StateMark></td>
              <td>
                Tested in Claude Code and with the MCP Inspector, not yet in Codex, Cursor or
                Copilot
              </td>
            </tr>
            <tr>
              <th scope="row">AI agents as apps on the desk</th>
              <td><StateMark done="half">Release candidate</StateMark></td>
              <td>
                An agent reads by itself, and asks the person before it changes anything.
                <a href="/docs/copilot">Qordia's copilot</a>, one on a model of yours, comes with
                the release after 0.1.0-rc.3. MCP clients, such as Claude Desktop, join as agents:
                <a href="/docs/mcp">tested</a> with the MCP Inspector so far
              </td>
            </tr>
            <tr>
              <th scope="row">One-line install, signed releases, updates</th>
              <td><StateMark done="half">Release candidate</StateMark></td>
              <td>
                Each version is checked against its release's signed statement. The MSIs are not
                signed with Authenticode yet, so Windows may warn about one you download.
                <a href="/docs/security/releases">How</a>
              </td>
            </tr>
            <tr>
              <th scope="row">Citrix, Azure Virtual Desktop and screen readers</th>
              <td><StateMark done="none">Not tried</StateMark></td>
              <td>
                There's a guide to each, and axe finds no accessibility problem in Qordia's own
                windows. Nobody has yet run a desk there, or listened to one
              </td>
            </tr>
            <tr>
              <th scope="row">macOS</th>
              <td><StateMark done="none">Beta, not tried</StateMark></td>
              <td>
                It builds and passes its tests on a Mac in CI. Nobody has used a desk on one yet.
                <a href="/docs/platforms">Supported platforms</a>
              </td>
            </tr>
          </tbody>
        </table>
      </section>
    </div>

    <div class="dark">
      <section id="contribute" class="band wrap">
        <h2>Working on Qordia itself</h2>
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
          <div class="wide">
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
  --end: 28px;
  --reach: calc(var(--edge) / 2);

  display: grid;
  gap: 40px 56px;
  padding-top: clamp(20px, 3.4vw, 52px);
  padding-bottom: var(--end);
}

.open {
  display: flex;
  flex-direction: column;
  gap: 22px;
}

.lead {
  max-width: 34em;
  color: #d5e2e2;
  font-size: clamp(19px, 17px + 0.35vw, 21px);
  line-height: 1.5;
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

.open .small code {
  color: #fff;
  font-size: 17px;
  line-height: 1.8;
}

@media (min-width: 1080px) {
  .hero {
    /* The page's cord crosses the first column and the gap, to the middle of the margin. */
    --reach: calc(62.5% + 56px + var(--edge) / 2);

    grid-template-columns: minmax(0, 5fr) minmax(0, 8fr);
  }

  .open {
    padding-top: 30px;
  }
}

.live {
  position: relative;
}

/* The page's cord, down the margin from the desk to the last part that listens. */
.live .band {
  position: relative;
}

.live .band::before {
  position: absolute;
  top: 0;
  bottom: 0;
  left: calc(var(--edge) / 2 - 2px);
  width: 4px;
  background: #ff3b25;
  content: '';
}

.live .panel .band::before {
  bottom: auto;
  height: calc(var(--space) + 20px);
}

.tap {
  --size: 26px;

  position: absolute;
  top: calc(var(--space) + 0.5 * var(--h2) - 13px);
  left: calc(var(--edge) / 2 - 13px);
}

/* What the desk says, on its way down the cord. */
.pulse {
  position: absolute;
  top: 0;
  left: 0;
  width: var(--edge);
  height: 100%;
  overflow: hidden;
  pointer-events: none;
}

.pulse::before {
  position: absolute;
  left: calc(50% - 2px);
  width: 4px;
  height: 160px;
  background: #fff;
  content: '';
  animation: down 1.1s ease-in both;
}

@keyframes down {
  from {
    top: -160px;
  }

  to {
    top: 100%;
  }
}

@media (prefers-reduced-motion: reduce) {
  .pulse {
    display: none;
  }
}

/* Where the margin is narrower than the dot. */
@media (max-width: 560px) {
  .tap {
    left: 1px;
    transform: scale(0.65);
    transform-origin: left;
  }
}

.band {
  --space: clamp(56px, 6.5vw, 96px);
  --h2: clamp(30px, 20px + 2vw, 48px);

  padding-top: var(--space);
  padding-bottom: var(--space);
}

.band:not(.columns) {
  display: flex;
  flex-direction: column;
  gap: clamp(26px, 3vw, 40px);
}

/* A section on the same ground as the one before it. */
.after {
  padding-top: 0;
}

.panel {
  background: var(--panel);
}

h2 {
  font-size: var(--h2);
  line-height: 1.08;
  letter-spacing: -0.02em;
}

.story > p {
  flex: 1 1 380px;
}

.aside {
  max-width: 62ch;
  color: var(--muted);
}

.beside {
  flex: 4 1 320px;
}

.wide {
  flex: 7 1 480px;
}

.manifest {
  flex: 7 1 520px;
}

.tools {
  flex: 12 1 560px;
}

.part {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 28px;
}

.part pre {
  flex: 3 1 420px;
  min-width: 0;
  overflow-x: auto;
}

.part p {
  flex: 1 1 190px;
  padding: 1px 0 8px;
  color: var(--teal);
  font: 500 16px/1.4 var(--sans);
}

@media (min-width: 641px) {
  .commands th {
    width: 52%;
  }

  .what th {
    width: 34%;
  }
}

.commands code {
  font-size: 15px;
}

.commands td code {
  white-space: nowrap;
}

/* On a phone each row is a paragraph under its name, for a table would not fit. */
@media (max-width: 640px) {
  table,
  tbody,
  tr,
  :is(th, td) {
    display: block;
  }

  thead {
    display: none;
  }

  tr {
    padding: 14px 0;
    border-bottom: 1px solid var(--rule);
  }

  .dark tr {
    border-color: rgb(255 255 255 / 28%);
  }

  :is(th, td) {
    width: auto;
    padding: 0 0 4px;
    border: 0;
  }
}

.message :deep(code) {
  font-size: 17px;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

.photos {
  display: grid;
  gap: 24px;
}

@media (min-width: 1080px) {
  .photos {
    grid-template-columns: minmax(0, 560fr) minmax(0, 621fr);
  }

  .photos figure:first-child {
    grid-column: 1 / -1;
  }
}

.photos img {
  display: block;
  box-sizing: border-box;
  max-width: 100%;
  height: 400px;
  object-fit: cover;
  object-position: top left;
  border: 1px solid rgb(255 255 255 / 25%);
}

.photos figure:first-child img {
  height: auto;
}

.photos figcaption {
  margin-top: 8px;
  color: var(--soft);
  font-size: 16px;
}
</style>
