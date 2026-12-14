//! C-ABI bridge to upstream AFF3CT v4.8.0 interleavers and LDPC puncturer.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

#include "Module/Interleaver/Interleaver.hpp"
#include "Module/Puncturer/LDPC/Puncturer_LDPC.hpp"
#include "Tools/Interleaver/LTE/Interleaver_core_LTE.hpp"
#include "Tools/Interleaver/Row_column/Interleaver_core_row_column.hpp"

struct Aff3ctInterleaverState {
    std::unique_ptr<aff3ct::tools::Interleaver_core<uint32_t>> core;
    aff3ct::module::Interleaver<float, uint32_t> module;

    Aff3ctInterleaverState(std::unique_ptr<aff3ct::tools::Interleaver_core<uint32_t>> c,
                           size_t stride)
      : core(std::move(c))
      , module(*core)
    {
        if (stride > 1) {
            core->set_n_frames(stride);
            module.set_n_frames(stride);
            module.set_n_frames_per_wave(stride);
        }
    }
};

extern "C" {

size_t
ratematch_aff3ct_build_lte(size_t len, uint32_t* out_lut)
{
    aff3ct::tools::Interleaver_core_LTE<uint32_t> core(static_cast<int>(len));
    const auto& lut = core.get_lut();
    if (out_lut != nullptr) {
        std::copy(lut.begin(), lut.end(), out_lut);
    }
    return lut.size();
}

size_t
ratematch_aff3ct_build_row_col(size_t len, size_t cols, uint32_t* out_lut)
{
    aff3ct::tools::Interleaver_core_row_column<uint32_t> core(
      static_cast<int>(len),
      static_cast<int>(cols),
      aff3ct::tools::Interleaver_core_row_column<uint32_t>::READ_ORDER::TOP_LEFT);
    const auto& lut = core.get_lut();
    if (out_lut != nullptr) {
        std::copy(lut.begin(), lut.end(), out_lut);
    }
    return lut.size();
}

Aff3ctInterleaverState*
ratematch_aff3ct_itl_lte_new(size_t len, size_t stride)
{
    auto core = std::make_unique<aff3ct::tools::Interleaver_core_LTE<uint32_t>>(static_cast<int>(len));
    return new Aff3ctInterleaverState(std::move(core), stride);
}

void
ratematch_aff3ct_itl_free(Aff3ctInterleaverState* state)
{
    delete state;
}

void
ratematch_aff3ct_itl_interleave_f32(Aff3ctInterleaverState* state, const float* nat, float* itl)
{
    state->module.interleave(nat, itl, -1, false);
}

void
ratematch_aff3ct_itl_deinterleave_f32(Aff3ctInterleaverState* state, const float* itl, float* nat)
{
    state->module.deinterleave(itl, nat, -1, false);
}

void
ratematch_aff3ct_itl_interleave_rows_f32(Aff3ctInterleaverState* state, const float* nat, float* itl)
{
    state->module.interleave_reordering(nat, itl, -1, false);
}

aff3ct::module::Puncturer_LDPC<int32_t, float>*
ratematch_aff3ct_punc_ldpc_new(size_t k,
                               size_t n,
                               size_t n_cw,
                               const uint8_t* pattern,
                               size_t pattern_len)
{
    std::vector<bool> bits(pattern_len);
    for (size_t i = 0; i < pattern_len; ++i) {
        bits[i] = pattern[i] != 0;
    }
    return new aff3ct::module::Puncturer_LDPC<int32_t, float>(
      static_cast<int>(k), static_cast<int>(n), static_cast<int>(n_cw), bits);
}

void
ratematch_aff3ct_punc_ldpc_free(aff3ct::module::Puncturer_LDPC<int32_t, float>* punc)
{
    delete punc;
}

void
ratematch_aff3ct_punc_ldpc_puncture_i32(aff3ct::module::Puncturer_LDPC<int32_t, float>* punc,
                                        const int32_t* x_n1,
                                        int32_t* x_n2)
{
    punc->puncture(x_n1, x_n2, -1, false);
}

void
ratematch_aff3ct_punc_ldpc_depuncture_f32(aff3ct::module::Puncturer_LDPC<int32_t, float>* punc,
                                          const float* y_n1,
                                          float* y_n2)
{
    punc->depuncture(y_n1, y_n2, -1, false);
}

} // extern "C"
