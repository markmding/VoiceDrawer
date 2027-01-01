<script lang="ts">
  import { onMount } from "svelte";
  import { BRAND, BRAND_FULL } from "../lib/brand";
  import { appInfoCache, cacheHub, ensureFresh } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";

  /** 应用版本号（来自后端 `app_info`，cache-hub 统一管理） */
  const version = $derived(appInfoCache.info?.version ?? null);

  onMount(async () => {
    await ensureFresh("config");
  });

  $effect(() => {
    if (cacheHub.dirty["config"]) void ensureFresh("config");
  });

  const year = new Date().getFullYear();

  /** 产品价值概览：六张卡片对应真实能力，按用户能得到什么来写 */
  const FEATURES = [
    {
      title: "about.featureRecordTitle",
      text: "about.featureRecordText",
      icon: "record",
    },
    {
      title: "about.featureMinutesTitle",
      text: "about.featureMinutesText",
      icon: "transcribe",
    },
    {
      title: "about.featureImportTitle",
      text: "about.featureImportText",
      icon: "local",
    },
    {
      title: "about.featureAskTitle",
      text: "about.featureAskText",
      icon: "ask",
    },
    {
      title: "about.featureEditTitle",
      text: "about.featureEditText",
      icon: "export",
    },
    {
      title: "about.featurePrivateTitle",
      text: "about.featurePrivateText",
      icon: "private",
    },
  ] as const;
</script>

<div class="about">
  <section class="hero">
    <img class="mark" src="/icon.png" alt="" aria-hidden="true" />
    <p class="eyebrow">{BRAND.name}</p>
    <h2 class="product-name">{BRAND_FULL}</h2>
    <p class="slogan">{t("about.slogan")}</p>
    <p class="tagline">{t("about.tagline")}</p>
    <div class="hero-meta">
      <span class="chip">{t("about.badge")}</span>
      {#if version}
        <span class="chip mono">v{version}</span>
      {/if}
    </div>
  </section>

  <section class="block">
    <h3 class="block-title">{t("about.featuresTitle")}</h3>
    <div class="features">
      {#each FEATURES as feature (feature.title)}
        <article class="feature">
          <span class="feature-icon" aria-hidden="true">
            {#if feature.icon === "local"}
              <svg viewBox="0 0 24 24">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M3 14h18" />
                <path d="M7 17h.01" />
              </svg>
            {:else if feature.icon === "record"}
              <svg viewBox="0 0 24 24">
                <rect x="9" y="3" width="6" height="11" rx="3" />
                <path d="M5 11a7 7 0 0 0 14 0" />
                <path d="M12 18v3" />
              </svg>
            {:else if feature.icon === "transcribe"}
              <svg viewBox="0 0 24 24">
                <path d="M3 12h2" />
                <path d="M7.5 8v8" />
                <path d="M12 5v14" />
                <path d="M16.5 9v6" />
                <path d="M21 12h-2" />
              </svg>
            {:else if feature.icon === "ask"}
              <svg viewBox="0 0 24 24">
                <path d="M21 12a8 8 0 0 1-8 8H5l-3 2 1.5-4A8 8 0 1 1 21 12z" />
                <path d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.7.4-1 .9-1 1.7" />
                <path d="M12 16h.01" />
              </svg>
            {:else if feature.icon === "private"}
              <svg viewBox="0 0 24 24">
                <path d="M12 3 4 6v6c0 4.5 3.4 8 8 9 4.6-1 8-4.5 8-9V6z" />
                <path d="m9 12 2 2 4-4" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24">
                <path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
                <path d="M14 3v6h6" />
                <path d="M12 12v6" />
                <path d="m9.5 15.5 2.5 2.5 2.5-2.5" />
              </svg>
            {/if}
          </span>
          <div>
            <h4>{t(feature.title)}</h4>
            <p>{t(feature.text)}</p>
          </div>
        </article>
      {/each}
    </div>
  </section>

  <section class="block info">
    <dl>
      <div class="row">
        <dt>{t("about.productName")}</dt>
        <dd>{BRAND_FULL}</dd>
      </div>
      <div class="row">
        <dt>{t("about.feedback")}</dt>
        <dd>
          <a class="mail" href={`mailto:${BRAND.feedbackEmail}`}>{BRAND.feedbackEmail}</a>
        </dd>
      </div>
      <div class="row">
        <dt>{t("about.license")}</dt>
        <dd>{t("about.licenseText")}</dd>
      </div>
      <div class="row">
        <dt>{t("about.copyright")}</dt>
        <dd>{t("about.copyrightText", { year, author: BRAND.author })}</dd>
      </div>
    </dl>
    <blockquote>
      <span class="quote-label">{t("about.vision")}</span>
      {t("about.visionText")}
    </blockquote>
  </section>
</div>

<style>
  /*
    0.9.0：整页改为「无边框卡片 + 大间距」。
    上一版每块都描一圈 1px 边框、上下留白 16px，文字几乎贴着边线，
    一屏里出现十几个框，看着拥挤。去掉边框、把留白提到 24–32px 之后，
    层级靠背景色差和间距表达，不再靠描边。
  */
  .about {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  /* ── 品牌 Hero ──
   *
   * 性能相关（2026-12-16）：用户反馈「打开关于页非常卡」。这里做了三处收敛：
   * 1. 光晕从额外的绝对定位元素（`.hero-glow`）改为 `.hero` 的**背景层** ——
   *    少一个独立绘制层，也少一次大面积合成；
   * 2. `.hero` 加 `contain: paint`，把栅格化范围锁在本元素内；
   * 3. 图标不再用 `filter: drop-shadow()`（见 `.mark`）。 */
  .hero {
    position: relative;
    overflow: hidden;
    contain: paint;
    text-align: center;
    padding: var(--space-8) var(--space-8) calc(var(--space-8) - var(--space-2));
    border: none;
    border-radius: var(--radius-lg);
    background:
      radial-gradient(
        circle at 50% -20%,
        color-mix(in srgb, var(--brand-accent) 22%, transparent),
        transparent 62%
      ),
      radial-gradient(
        ellipse 80% 55% at 50% 100%,
        color-mix(in srgb, var(--brand-accent) 10%, transparent),
        transparent 68%
      ),
      var(--bg-surface);
  }

  /* 产品图标（与安装包 / 窗口 / 托盘同源）。源图自带透明圆角，
     不再叠加 border-radius / box-shadow —— 那会沿外接方形裁切和投影。

     注意：**不要加 `filter: drop-shadow()`**。它需要按 alpha 通道现算阴影，
     会把 64px 的图提升为独立合成层并逐帧栅格化，是这一页卡顿的主要嫌疑。 */
  .mark {
    display: block;
    width: 64px;
    height: 64px;
    margin: 0 auto var(--space-4);
    object-fit: contain;
  }

  .eyebrow {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: var(--brand-accent);
  }

  .product-name {
    margin: var(--space-1) 0 0;
    font-size: 26px;
    font-weight: 600;
    letter-spacing: 0.01em;
    color: var(--fg-base);
  }

  .slogan {
    margin: var(--space-2) 0 0;
    font-size: 14px;
    color: var(--fg-muted);
  }

  .tagline {
    margin: var(--space-1) 0 0;
    font-size: 12px;
    line-height: 1.6;
    color: var(--fg-subtle);
  }

  .hero-meta {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    padding: 2px 10px;
    border: 1px solid color-mix(in srgb, var(--brand-accent) 30%, var(--border-base));
    border-radius: 999px;
    background: color-mix(in srgb, var(--brand-accent) 8%, transparent);
    color: var(--brand-accent);
    font-size: 11px;
  }

  /* ── 内容区块 ── */
  .block {
    padding: var(--space-6) var(--space-8);
    border: none;
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
  }

  .block-title {
    margin: 0 0 var(--space-4);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
  }

  .features {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6) var(--space-4);
  }

  /* 功能项不再各自描边套框，靠间距和图标分组 */
  .feature {
    display: flex;
    gap: var(--space-3);
    padding: 0;
    border: none;
    background: none;
  }

  .feature-icon {
    flex-shrink: 0;
    width: 34px;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--brand-accent) 12%, transparent);
    color: var(--brand-accent);
  }

  .feature-icon svg {
    width: 19px;
    height: 19px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .feature h4 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-base);
  }

  .feature p {
    margin: 2px 0 0;
    font-size: 12px;
    line-height: 1.7;
    color: var(--fg-subtle);
  }

  /* 反馈邮箱用等宽字，点击可唤起邮件客户端 */
  .mail {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--brand-accent);
    text-decoration: none;
  }

  .mail:hover {
    text-decoration: underline;
  }

  /* ── 信息与愿景 ── */
  .info dl {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6) var(--space-8);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  dt {
    font-size: 11px;
    color: var(--fg-subtle);
  }

  dd {
    margin: 0;
    font-size: 13px;
    color: var(--fg-base);
    line-height: 1.6;
  }

  blockquote {
    position: relative;
    margin: var(--space-6) 0 0;
    padding: var(--space-4) var(--space-6);
    border-left: 3px solid var(--brand-accent);
    border-radius: 0 var(--radius-md) var(--radius-md) 0;
    background: color-mix(in srgb, var(--brand-accent) 6%, transparent);
    font-size: 12px;
    line-height: 1.8;
    color: var(--fg-muted);
  }

  .quote-label {
    display: block;
    margin-bottom: 2px;
    font-size: 11px;
    font-weight: 600;
    color: var(--brand-accent);
  }

  .mono {
    font-family: var(--font-mono);
  }

  @media (max-width: 820px) {
    .features,
    .info dl {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
