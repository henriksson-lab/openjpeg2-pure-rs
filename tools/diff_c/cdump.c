/* cdump: decode with libopenjp2 and dump geometry + raw i32 samples.
 * usage: cdump in out reduce layers region(x0,y0,x1,y1|-) comps(a,b|-) tile(-1) */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "openjpeg.h"
static void quiet(const char *m, void *d) { (void)m; (void)d; }
static void err_cb(const char *m, void *d) { (void)d; fprintf(stderr, "C: %s", m); }
int main(int argc, char **argv) {
  if (argc < 8) { fprintf(stderr, "usage\n"); return 2; }
  const char *in = argv[1], *out = argv[2];
  int reduce = atoi(argv[3]), layers = atoi(argv[4]), tile = atoi(argv[7]);
  FILE *f = fopen(in, "rb"); unsigned char hdr[12] = {0}; if (fread(hdr, 1, 12, f) < 2) return 2; fclose(f);
  OPJ_CODEC_FORMAT fmt = (hdr[0] == 0xff && hdr[1] == 0x4f) ? OPJ_CODEC_J2K : OPJ_CODEC_JP2;
  opj_dparameters_t p; opj_set_default_decoder_parameters(&p);
  p.cp_reduce = reduce; p.cp_layer = layers;
  opj_codec_t *c = opj_create_decompress(fmt);
  opj_set_info_handler(c, quiet, 0); opj_set_warning_handler(c, quiet, 0); opj_set_error_handler(c, err_cb, 0);
  if (!opj_setup_decoder(c, &p)) { printf("ERR setup\n"); return 1; }
  opj_stream_t *s = opj_stream_create_default_file_stream(in, 1);
  opj_image_t *im = NULL;
  if (!opj_read_header(s, c, &im)) { printf("ERR header\n"); return 1; }
  if (strcmp(argv[6], "-")) {
    OPJ_UINT32 idx[64]; int n = 0; char *t = strtok(argv[6], ",");
    while (t && n < 64) { idx[n++] = atoi(t); t = strtok(NULL, ","); }
    if (!opj_set_decoded_components(c, n, idx, 0)) { printf("ERR comps\n"); return 1; }
  }
  if (tile >= 0) {
    if (!opj_get_decoded_tile(c, s, im, tile)) { printf("ERR tile\n"); return 1; }
  } else {
    int x0 = 0, y0 = 0, x1 = 0, y1 = 0; /* opj_decompress always sets the area */
    if (strcmp(argv[5], "-")) sscanf(argv[5], "%d,%d,%d,%d", &x0, &y0, &x1, &y1);
    if (!getenv("CDUMP_NO_AREA") && !opj_set_decode_area(c, im, x0, y0, x1, y1)) { printf("ERR area\n"); return 1; }
    if (!opj_decode(c, s, im)) { printf("ERR decode\n"); return 1; }
    if (!opj_end_decompress(c, s)) { printf("ERR end\n"); return 1; }
  }
  FILE *o = fopen(out, "wb");
  fprintf(o, "img %u %u %u %u n=%u cs=%d\n", im->x0, im->y0, im->x1, im->y1, im->numcomps, (int)im->color_space);
  for (unsigned i = 0; i < im->numcomps; i++) {
    opj_image_comp_t *k = &im->comps[i];
    fprintf(o, "comp %u w=%u h=%u x0=%u y0=%u dx=%u dy=%u prec=%u sgnd=%u alpha=%u\n", i, k->w, k->h, k->x0, k->y0, k->dx, k->dy, k->prec, k->sgnd, k->alpha);
  }
  for (unsigned i = 0; i < im->numcomps; i++) {
    opj_image_comp_t *k = &im->comps[i];
    if (k->data) fwrite(k->data, 4, (size_t)k->w * k->h, o);
    else fprintf(o, "NODATA %u\n", i);
  }
  fclose(o);
  printf("OK\n");
  return 0;
}
