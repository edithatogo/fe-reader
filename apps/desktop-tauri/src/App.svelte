<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import type {
    DesktopSearchResponse,
    FacadeOperationSpec,
    RecentDocumentEntry,
    SemanticOverlayNode,
  } from './lib/bindings';

  let docPath = $state('');
  let pageIndex = $state(0);
  let scale = $state(1.0);
  let searchQuery = $state('');
  let statusMessage = $state('Open a local PDF to begin.');
  let recents = $state<RecentDocumentEntry[]>([]);
  let searchHits = $state<DesktopSearchResponse | null>(null);
  let overlayNodes = $state<SemanticOverlayNode[]>([]);
  let catalog = $state<FacadeOperationSpec[]>([]);
  let canvasEl: HTMLCanvasElement | null = null;
  let activeTileController: AbortController | null = null;

  async function loadCatalog() {
    catalog = await invoke<FacadeOperationSpec[]>('desktop_facade_catalog');
  }

  async function openDocument() {
    if (!docPath.trim()) return;
    try {
      const res = await invoke<{ recents: RecentDocumentEntry[]; summary: { header: { version: string } } }>(
        'desktop_open_document',
        { path: docPath }
      );
      recents = res.recents;
      statusMessage = `Opened PDF ${res.summary.header.version}`;
      overlayNodes = await invoke<SemanticOverlayNode[]>('desktop_semantic_overlay', {
        path: docPath,
      });
      await renderViewportTile();
    } catch (err) {
      statusMessage = `Open failed: ${String(err)}`;
    }
  }

  async function renderViewportTile() {
    if (!docPath.trim() || !canvasEl) return;
    if (activeTileController) {
      activeTileController.abort();
      await invoke('desktop_cancel_render').catch(() => {});
    }
    activeTileController = new AbortController();
    const width = 512;
    const height = 512;
    const rgbaBuffer = await invoke<ArrayBuffer>('desktop_render_tile_binary', {
      path: docPath,
      pageIndex,
      x: 0,
      y: 0,
      width,
      height,
      scale,
      rotationDegrees: 0,
    });
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;
    const bytes = new Uint8ClampedArray(rgbaBuffer);
    const img = new ImageData(bytes, Math.round(width * scale), Math.round(height * scale));
    canvasEl.width = img.width;
    canvasEl.height = img.height;
    ctx.putImageData(img, 0, 0);
  }

  async function runSearch() {
    if (!docPath.trim() || !searchQuery.trim()) return;
    searchHits = await invoke<DesktopSearchResponse>('desktop_search_document', {
      path: docPath,
      query: searchQuery,
      caseSensitive: false,
    });
  }

  async function planMetadataUpdate() {
    if (!docPath.trim()) return;
    const plan = await invoke<{ plan: { plan_id: string; write_mode: string } }>(
      'desktop_plan_metadata_update',
      { path: docPath, key: 'Title', value: 'Reviewed Draft' }
    );
    statusMessage = `Planned (read-only): ${plan.plan.plan_id} (${plan.plan.write_mode})`;
  }

  async function planWorkflow(kind: string) {
    if (!docPath.trim()) return;
    const plan = await invoke<{ plan_id: string; write_mode: string }>(
      'desktop_plan_workflow_action',
      { path: docPath, kind }
    );
    statusMessage = `Planned ${kind}: ${plan.plan_id} (${plan.write_mode})`;
  }

  $effect(() => {
    void loadCatalog();
  });
</script>

<main class="shell" aria-label="Fe Reader Desktop Shell">
  <header class="toolbar">
    <input
      aria-label="Local PDF path"
      bind:value={docPath}
      placeholder="Path to local PDF..."
    />
    <button onclick={openDocument}>Open</button>
    <button onclick={() => { pageIndex = Math.max(0, pageIndex - 1); void renderViewportTile(); }}>Prev</button>
    <button onclick={() => { pageIndex += 1; void renderViewportTile(); }}>Next</button>
    <button onclick={() => { scale = Math.min(3, scale + 0.25); void renderViewportTile(); }}>Zoom +</button>
    <button onclick={() => { scale = Math.max(0.5, scale - 0.25); void renderViewportTile(); }}>Zoom -</button>
    <input aria-label="Search document" bind:value={searchQuery} placeholder="Search..." />
    <button onclick={runSearch}>Search</button>
    <button onclick={planMetadataUpdate}>Plan Metadata</button>
    <button onclick={() => planWorkflow('annotation')}>Plan Annotation</button>
    <button onclick={() => planWorkflow('form_fill')}>Plan Form</button>
    <button onclick={() => planWorkflow('page_organization')}>Plan Pages</button>
    <button onclick={() => planWorkflow('redaction')}>Plan Redact</button>
    <button onclick={() => planWorkflow('conversion')}>Plan Convert</button>
  </header>

  <section class="workspace">
    <aside aria-label="Recents and Facade Operations">
      <h2>Recents ({recents.length})</h2>
      <ul>
        {#each recents as item}
          <li>{item.display_name}</li>
        {/each}
      </ul>
      <h2>Operations ({catalog.length})</h2>
      <ul>
        {#each catalog as op}
          <li>{op.operation_id}</li>
        {/each}
      </ul>
      {#if searchHits}
        <h2>Hits ({searchHits.hits.length})</h2>
      {/if}
    </aside>

    <div class="viewport" role="region" aria-label="PDF Viewport">
      <canvas bind:this={canvasEl}></canvas>
      <div class="semantic-overlay" role="document" aria-label="PDF Accessible Text Layer">
        {#each overlayNodes.filter((n) => n.page_index === pageIndex) as node}
          <p role={node.role}>{node.text}</p>
        {/each}
      </div>
    </div>
  </section>

  <footer role="status">{statusMessage}</footer>
</main>
