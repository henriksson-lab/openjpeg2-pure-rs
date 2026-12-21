/* cenc spec samples.bin out : encode with libopenjp2 from a line-based spec.
 * The Rust twin is diffhook.rs (rdump.bin enc ...); both must parse the same keys.
 * Spec keys (one per line, "key value..."):
 *   image W H X0 Y0 NCOMPS COLORSPACE   comp DX DY PREC SGND (one per component)
 *   jp2 0|1  threads N  tiles TX0 TY0 TDX TDY  tileorigin TX0 TY0
 *   rates r1,r2,..  quality q1,..  csty N  prog 0..4  numres N  cblk W H  mode N  irrev 0|1
 *   roi COMP SHIFT  prcw w1,..  prch h1,..  tp R|L|C  mct N  rsiz N  max_cs_size N
 *   max_comp_size N  comment TEXT  poc TILE RES0 COMP0 LAY1 RES1 COMP1 PROG  extra KEY=VALUE
 * samples.bin: each component's w*h samples as little-endian int32, component-major,
 * w = ceil((X0+W)/DX) - ceil(X0/DX) (likewise h). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "openjpeg.h"
static void quiet(const char *m, void *d) { (void)m; (void)d; }
static void err_cb(const char *m, void *d) { (void)d; fprintf(stderr, "C: %s", m); }
static int parse_list_f(char *s, float *out) { int n = 0; char *t = strtok(s, ","); while (t) { out[n++] = (float)atof(t); t = strtok(NULL, ","); } return n; }
static int parse_list_i(char *s, int *out) { int n = 0; char *t = strtok(s, ","); while (t) { out[n++] = atoi(t); t = strtok(NULL, ","); } return n; }
int main(int argc, char **argv) {
  if (argc < 4) return 2;
  FILE *sp = fopen(argv[1], "r"); char line[4096];
  opj_cparameters_t p; opj_set_default_encoder_parameters(&p);
  int W = 0, H = 0, X0 = 0, Y0 = 0, NC = 0, CS = 0, nc = 0, jp2 = 0, threads = 0;
  opj_image_cmptparm_t cp[64]; memset(cp, 0, sizeof cp);
  char extra[8][64]; int nextra = 0; static char comment[1024];
  while (fgets(line, sizeof line, sp)) {
    line[strcspn(line, "\n")] = 0;
    char key[64], val[4000]; val[0] = 0;
    if (sscanf(line, "%63s %3999[^\n]", key, val) < 1) continue;
    if (!strcmp(key, "image")) sscanf(val, "%d %d %d %d %d %d", &W, &H, &X0, &Y0, &NC, &CS);
    else if (!strcmp(key, "comp")) { unsigned dx, dy, prec, sg; sscanf(val, "%u %u %u %u", &dx, &dy, &prec, &sg);
      cp[nc].dx = dx; cp[nc].dy = dy; cp[nc].prec = prec; cp[nc].sgnd = sg;
      cp[nc].x0 = (X0 + dx - 1) / dx; cp[nc].y0 = (Y0 + dy - 1) / dy;
      cp[nc].w = (X0 + W + dx - 1) / dx - cp[nc].x0; cp[nc].h = (Y0 + H + dy - 1) / dy - cp[nc].y0; nc++; }
    else if (!strcmp(key, "jp2")) jp2 = atoi(val);
    else if (!strcmp(key, "threads")) threads = atoi(val);
    else if (!strcmp(key, "tiles")) { p.tile_size_on = 1; sscanf(val, "%d %d %d %d", &p.cp_tx0, &p.cp_ty0, &p.cp_tdx, &p.cp_tdy); }
    else if (!strcmp(key, "tileorigin")) sscanf(val, "%d %d", &p.cp_tx0, &p.cp_ty0);
    else if (!strcmp(key, "rates")) { p.tcp_numlayers = parse_list_f(val, p.tcp_rates); p.cp_disto_alloc = 1; }
    else if (!strcmp(key, "quality")) { p.tcp_numlayers = parse_list_f(val, p.tcp_distoratio); p.cp_fixed_quality = 1; }
    else if (!strcmp(key, "csty")) p.csty = atoi(val);
    else if (!strcmp(key, "prog")) p.prog_order = (OPJ_PROG_ORDER)atoi(val);
    else if (!strcmp(key, "numres")) p.numresolution = atoi(val);
    else if (!strcmp(key, "cblk")) sscanf(val, "%d %d", &p.cblockw_init, &p.cblockh_init);
    else if (!strcmp(key, "mode")) p.mode = atoi(val);
    else if (!strcmp(key, "irrev")) p.irreversible = atoi(val);
    else if (!strcmp(key, "roi")) sscanf(val, "%d %d", &p.roi_compno, &p.roi_shift);
    else if (!strcmp(key, "prcw")) { p.res_spec = parse_list_i(val, p.prcw_init); p.csty |= 1; }
    else if (!strcmp(key, "prch")) parse_list_i(val, p.prch_init);
    else if (!strcmp(key, "tp")) { p.tp_on = 1; p.tp_flag = val[0]; }
    else if (!strcmp(key, "mct")) p.tcp_mct = (char)atoi(val);
    else if (!strcmp(key, "rsiz")) p.rsiz = (OPJ_UINT16)atoi(val);
    else if (!strcmp(key, "max_cs_size")) p.max_cs_size = atoi(val);
    else if (!strcmp(key, "max_comp_size")) p.max_comp_size = atoi(val);
    else if (!strcmp(key, "comment")) { strcpy(comment, val); p.cp_comment = comment; }
    else if (!strcmp(key, "poc")) { opj_poc_t *q = &p.POC[p.numpocs++]; int prg;
      sscanf(val, "%u %u %u %u %u %u %d", &q->tile, &q->resno0, &q->compno0, &q->layno1, &q->resno1, &q->compno1, &prg); q->prg1 = (OPJ_PROG_ORDER)prg; }
    else if (!strcmp(key, "extra")) strcpy(extra[nextra++], val);
    else { fprintf(stderr, "bad key %s\n", key); return 2; }
  }
  fclose(sp);
  opj_image_t *im = opj_image_create(nc, cp, (OPJ_COLOR_SPACE)CS);
  im->x0 = X0; im->y0 = Y0; im->x1 = X0 + W; im->y1 = Y0 + H;
  FILE *sf = fopen(argv[2], "rb");
  for (int i = 0; i < nc; i++) { size_t n = (size_t)cp[i].w * cp[i].h; if (fread(im->comps[i].data, 4, n, sf) != n) { fprintf(stderr, "short samples\n"); return 2; } }
  fclose(sf);
  opj_codec_t *c = opj_create_compress(jp2 ? OPJ_CODEC_JP2 : OPJ_CODEC_J2K);
  opj_set_info_handler(c, quiet, 0); opj_set_warning_handler(c, quiet, 0); opj_set_error_handler(c, err_cb, 0);
  if (threads) opj_codec_set_threads(c, threads);
  if (!opj_setup_encoder(c, &p, im)) { printf("ERR setup\n"); return 1; }
  if (nextra) { const char *opts[9]; for (int i = 0; i < nextra; i++) opts[i] = extra[i]; opts[nextra] = NULL;
    if (!opj_encoder_set_extra_options(c, opts)) { printf("ERR extra\n"); return 1; } }
  opj_stream_t *s = opj_stream_create_default_file_stream(argv[3], 0);
  if (!opj_start_compress(c, im, s)) { printf("ERR start\n"); return 1; }
  if (!opj_encode(c, s)) { printf("ERR encode\n"); return 1; }
  if (!opj_end_compress(c, s)) { printf("ERR end\n"); return 1; }
  opj_stream_destroy(s);
  printf("OK\n");
  return 0;
}
